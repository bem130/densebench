"""Run the two-core functional test. No cycle counts are inferred from this machine."""
import argparse
from pathlib import Path
import subprocess


def check(image, schedule):
    run = subprocess.run([
        "qemu-system-arm", "-M", "mps2-an521", "-smp", "2", "-accel", f"tcg,thread={schedule}",
        "-display", "none", "-serial", "none", "-monitor", "none",
        "-semihosting-config", "enable=on,target=native", "-kernel", str(image),
    ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
    # SYS_EXIT can return zero even on the guest panic path. Require both
    # checks to finish on core 0, after the last release from core 1.
    markers = ["AN521 held frame OK", "AN521 120 updates OK"]
    lines = [s for s in run.stdout.splitlines() if s.startswith("AN521 ")]
    if run.returncode or "panic" in run.stdout or lines != markers:
        raise RuntimeError(f"AN521 {schedule}: {run.stdout[-2000:]}")
    print(f"AN521, TCG {schedule}: held frame and 120 pixel comparisons at 1280x720 passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("image", type=Path, nargs="?",
                        default="target/thumbv8m.main-none-eabihf/embedded/examples/an521")
    args = parser.parse_args()
    for schedule in ("multi", "single"):
        check(args.image, schedule)
