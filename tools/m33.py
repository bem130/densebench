"""Estimate instruction counts using a known loop and QEMU virtual time."""
import argparse
import json
import pathlib
import subprocess


def read_ticks(image):
    run = subprocess.run([
        "qemu-system-arm", "-M", "mps2-an505", "-display", "none", "-serial", "none",
        "-monitor", "none", "-semihosting-config", "enable=on,target=native",
        "-icount", "shift=0,sleep=off", "-kernel", str(image),
    ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
    if run.returncode:
        raise RuntimeError(run.stdout)
    ticks = {}
    for line in run.stdout.splitlines():
        fields = line.split()
        if len(fields) == 2 and fields[1].isdigit():
            ticks.setdefault(fields[0], []).append(int(fields[1]))
    if 'panic' in run.stdout or not ticks.get('calibration', [0])[0]:
        raise RuntimeError(run.stdout[-3000:])
    return ticks


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("image", type=pathlib.Path, nargs="?",
                        default="target/thumbv8m.main-none-eabihf/embedded/examples/wvga")
    parser.add_argument("--json", type=pathlib.Path, help="write counts and scenario estimates")
    parser.add_argument("--cpi", type=float, default=2.0, help="assumed cycles per guest instruction")
    args = parser.parse_args()
    if not 0 < args.cpi < float("inf"):
        parser.error("--cpi must be finite and positive")
    if not args.image.is_file():
        parser.error(f"Build the Cortex-M33 example first: {args.image}")
    ticks = read_ticks(args.image)
    required = {"calibration", "clear", "scene", "cached", "resize_full", "cursor", "layout_x100",
                "trace_narrow", "trace_center", "trace_wide", "trace_332", "scope_111", "scope_332",
                "imu_111", "imu_332", "data_436", "data_6000", "scope_step", "imu_step", "all17_aggregate"}
    required.update(f"band{i}" for i in range(8))
    if not required <= ticks.keys():
        raise RuntimeError(f"Missing counters: {required - ticks.keys()}")
    unit = 200_000 / ticks.pop("calibration")[0]
    print(f"Calibration: ~{unit:.1f} guest instructions/tick")
    counts = {key: [round(t * unit) for t in values] for key, values in ticks.items()}
    for key, values in counts.items():
        expected = 60 if key.startswith(("band", "imu_", "scope_")) else 1
        if len(values) != expected:
            raise RuntimeError(f"Expected {expected} samples of {key}, got {len(values)}")
    for fmt in ("111", "332"):
        for key, data in (("scope", "data_436"), ("imu", "data_6000")):
            draw = counts[f"{key}_{fmt}"]
            totals = [u+d for u, d in zip(counts[f"{key}_step"], draw)]
            counts[f"{key}_total_{fmt}"] = [counts[data][0]+d for d in draw]
            counts[f"{key}_live_{fmt}"] = totals
            counts[f"{key}_30hz_{fmt}"] = totals
    print(f"Estimated spare at {args.cpi:g} cycles/instruction (not RP2350 timings)")
    print("Workload                  mean         peak   mean spare  min spare  max CPI at peak")
    estimates = {}
    for name, values in counts.items():
        value, peak = round(sum(values) / len(values)), max(values)
        budget = 4960 * (60 if name.startswith("band") else 500)
        if "_30hz_" in name:
            budget *= 2
        spare = 100 * (1 - value * args.cpi / budget)
        minimum = 100 * (1 - peak * args.cpi / budget)
        limit = budget / peak if peak else None
        estimates[name] = dict(instructions=value, peak=peak, samples=len(values), cycles=budget,
                               spare_pct=round(spare, 2), min_spare_pct=round(minimum, 2), max_cpi=limit)
        print(f"{name:20} {value:10,} {peak:12,}  {spare:8.1f}% {minimum:8.1f}%   {limit or 0:9.2f}")
    if args.json:
        args.json.write_text(json.dumps({"cpi": args.cpi, "estimates": estimates}, indent=2) + "\n",
                             encoding="utf-8")
    if ticks["cached"][0] >= ticks["scene"][0]:
        raise RuntimeError("No reduction in the cached rendering path")


if __name__ == "__main__":
    main()
