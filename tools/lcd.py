"""Estimate the blocking-SPI frame time from paired CPU counts and wire bytes."""
import argparse
import json
import math
import pathlib
from statistics import mean

from m33 import read_ticks


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("image", type=pathlib.Path, nargs="?",
                        default="target/thumbv8m.main-none-eabihf/embedded/examples/lcd")
    parser.add_argument("--cpi", type=float, default=2.0, help="assumed cycles per instruction")
    parser.add_argument("--spi-mhz", type=float, default=9.375, help="SPI clock in MHz")
    parser.add_argument("--json", type=pathlib.Path, help="write paired samples for the gallery")
    args = parser.parse_args()
    if any(not math.isfinite(v) or v <= 0 for v in (args.cpi, args.spi_mhz)):
        parser.error("clock and CPI must be positive and finite")
    ticks = read_ticks(args.image)
    scale = 200_000 / ticks["calibration"][0]
    modes = ("scope_lcd240", "imu_lcd240", "scope_lcd320", "imu_lcd320")
    sizes = ticks["lcd_bytes"]
    if len(sizes) != len(modes) * 60 or any(len(ticks[name]) != 60 for name in modes):
        raise RuntimeError("Expected one full sweep per LCD workload")
    print(f"AN505 instruction estimate at 150 MHz, {args.cpi:g} CPI and {args.spi_mhz:g} MHz SPI")
    print("Workload       mean instr   peak instr  mean B  peak B   peak ms   min spare at 30 Hz")
    samples = {}
    for i, name in enumerate(modes):
        ins = [round(t * scale) for t in ticks[name]]
        wire = sizes[60*i:60*(i+1)]
        samples[name] = list(zip(ins, wire))
        # Pair each CPU sample with its actual SPI payload, including window commands.
        ms = [n * args.cpi / 150_000 + 8 * size / (args.spi_mhz * 1000)
              for n, size in zip(ins, wire)]
        print(f"{name:14} {mean(ins):10.0f} {max(ins):12} {mean(wire):7.1f} {max(wire):7}"
              f" {max(ms):9.3f} {100 - 3 * max(ms):13.1f}%")
    if args.json:
        args.json.parent.mkdir(exist_ok=True, parents=True)
        args.json.write_text(json.dumps({"spi_mhz": args.spi_mhz, "samples": samples}) + "\n",
                             encoding="utf-8")


if __name__ == "__main__":
    main()
