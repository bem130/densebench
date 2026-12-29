"""Estimate frame cost and band deadlines for fixed-size streaming buffers."""
import argparse
import json
from pathlib import Path
from statistics import mean
from m33 import read_ticks


# width, height, lines/band, number of buffers, system Hz, clocks/line, lines/frame
MODES = {
    "svga_332": (800, 600, 120, 4, 120_000_000, 3168, 628),
    "hd_111": (1280, 720, 120, 4, 148_500_000, 3300, 750),
    "hd_332": (1280, 720, 90, 4, 148_500_000, 3300, 750),
    "fhd_111": (1920, 1080, 135, 4, 148_500_000, 4400, 1125),
    "fhd_332": (1920, 1080, 54, 4, 148_500_000, 4400, 1125),
}


def deadline(frames, cpi, rows, pool, line, total):
    """The control DMA starts n+1. At completion of n, arm n+2 and release n."""
    bands = len(frames[0]) - 1

    def end(i):
        frame, band = divmod(i, bands)
        return (frame * total + (band + 1) * rows) * line

    finished = end(-pool)
    margin = float("inf")
    i = 0
    for frame in frames * 2:  # cover the transition from the final sample to the first
        for j, cost in enumerate(frame[1:]):
            start = end(i - pool)
            due = end(i - 2)
            work = cost + (frame[0] if not j else 0)
            finished = max(finished, start) + work * cpi
            margin = min(margin, due - finished)
            i += 1
    return margin


def analyze(values, mode, fmt, cpi):
    width, height, rows, pool, hz, line, total = mode
    packing = {"111": 10, "332": 4}[fmt]
    if (min(mode) < 1 or height > total or height % rows or width % packing
            or not 3 <= pool <= height // rows):
        raise ValueError(f"Invalid scanout geometry: {mode}, {fmt}")
    stride = height // rows + 1
    if len(values) != 60 * stride or min(values) < 0 or not any(values):
        raise ValueError(f"Unexpected samples or invalid mode: {mode}, {len(values)}")
    frames = [values[i:i+stride] for i in range(0, len(values), stride)]
    counts = list(map(sum, frames))
    budget = line * total
    # Require both sustained throughput and punctual handoff to the control DMA.
    low, high = 0, budget / mean(counts)
    for _ in range(22):
        mid = (low + high) / 2
        if deadline(frames, mid, rows, pool, line, total) >= 0:
            low = mid
        else:
            high = mid
    return dict(
        width=width, height=height, hz=hz, scan_hz=hz / budget, cycles=budget,
        band_lines=rows, buffers=pool, buffer_bytes=width * rows * pool * 4 // packing,
        samples=len(frames), instructions=round(mean(counts)), peak=max(counts),
        band_peak=max(max(f[1:]) for f in frames),
        band_cycles=line * rows, max_cpi=low,
        spare_pct=100 * (1 - mean(counts) * cpi / budget),
        min_spare_pct=100 * (1 - max(counts) * cpi / budget),
        deadline_cycles=round(deadline(frames, cpi, rows, pool, line, total)),
    )


def analyze_cores(draw, publish, mode, cpi):
    """One slot becomes free only after core 0 applies the last update.

    For three bands in flight the release of each render buffer is fixed
    by scanout, provided all band deadlines are met. Count the time for
    apply AND the following publication against that frame's budget.
    """
    core0 = analyze(draw, mode, "332", cpi)
    if (core0["buffers"] != 3 or len(publish) != core0["samples"] or min(publish) <= 0):
        raise ValueError("Invalid multicore geometry or producer samples")
    stride = core0["height"] // core0["band_lines"] + 1
    apply = draw[::stride]
    # Packet n+1 is prepared after packet n has been read. Repeat the trace
    # at the wrap boundary just as in the band deadline calculation.
    worst = max(a + p for a, p in zip(apply, publish[1:] + publish[:1]))
    budget = core0["cycles"]
    return dict(
        core0=core0, apply=round(mean(apply)), publish=round(mean(publish)),
        publish_peak=max(publish), handoff_peak=worst,
        core1_spare_pct=100 * (1 - mean(publish) * cpi / budget),
        core1_min_spare_pct=100 * (1 - max(publish) * cpi / budget),
        handoff_cycles=round(budget - worst * cpi),
        max_cpi=min(core0["max_cpi"], budget / worst),
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("image", nargs="?", type=Path,
                        default="target/thumbv8m.main-none-eabihf/embedded/examples/resolution")
    parser.add_argument("--ticks", type=Path, help="reuse a captured QEMU tick sequence")
    parser.add_argument("--json", type=Path, help="output for the HTTP gallery")
    parser.add_argument("--cpi", type=float, default=2.0)
    args = parser.parse_args()
    if not 0 < args.cpi < float("inf"):
        parser.error("--cpi must be positive and finite")
    ticks = json.loads(args.ticks.read_text(encoding="utf-8")) if args.ticks else read_ticks(args.image)
    unit = 200_000 / ticks["calibration"][0]
    extra = {scene+"_"+stage for scene in ("scope", "imu") for stage in ("draw", "publish")}
    if extra.intersection(ticks) and not extra.issubset(ticks):
        raise ValueError(f"Missing paired counters: {extra - ticks.keys()}")
    counts = {key: [round(t * unit) for t in values] for key, values in ticks.items()}
    estimates = {}
    print("scenario           SRAM (B)      mean     peak    spare   min   cycles left at handoff   max CPI")
    for key, mode in MODES.items():
        for scene in ("scope", "imu"):
            name = f"{scene}_{key}"
            values = counts[name]
            variants = {name: mode}
            if key.startswith("hd_"):
                variants[name.replace("_hd_", "_hd30_")] = (*mode[:3], 3, mode[4], 6600, 750)
            for variant, settings in variants.items():
                r = analyze(values, settings, key[-3:], args.cpi)
                print(f"{variant:18} {r['buffer_bytes']:8,} {r['instructions']:9,} {r['peak']:9,} "
                      f"{r['spare_pct']:5.1f}% {r['min_spare_pct']:5.1f}% "
                      f"{r['deadline_cycles']:19,} {r['max_cpi']:10.3f}")
                estimates[variant] = r
                if variant == f"{scene}_hd30_332" and extra.issubset(ticks):
                    pair = analyze_cores(counts[scene+"_draw"], counts[scene+"_publish"], settings, args.cpi)
                    r["dual"] = pair
                    draw = pair["core0"]
                    print(f"  dual: core 0 {draw['spare_pct']:.2f}% free, core 1 {pair['core1_spare_pct']:.2f}% free, "
                          f"band margin {draw['deadline_cycles']:,} cycles, update margin {pair['handoff_cycles']:,} cycles")
    if args.json:
        args.json.write_text(json.dumps(dict(cpi=args.cpi, estimates=estimates), indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
