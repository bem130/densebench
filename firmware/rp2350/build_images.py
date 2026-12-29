"""Build and validate local RP2350 examples without accessing a board."""
import argparse
import shutil
import subprocess
from pathlib import Path

from check_image import compare_uf2, load_image


HERE = Path(__file__).resolve().parent
TARGET = "thumbv8m.main-none-eabihf"
ROOT = HERE.parents[1]


def variants(group):
    if group in ("lcd", "all"):
        yield "lcd-st7789-240x240", "densebench-lcd", ["lcd"]
        yield "lcd-st7789-320x240", "densebench-lcd", ["lcd-wide"]
        yield "lcd-ili9341-320x240", "densebench-lcd", ["ili9341"]
    if group == "lcd":
        return
    if group in ("wvga", "all"):
        for mode in ("scope", "imu", "trace"):
            for fmt in ("332", "111"):
                features = ([] if mode == "trace" else [mode]) + (["rgb332"] if fmt == "332" else [])
                yield f"{mode}-{fmt}", "densebench-vga", features
    if group == "wvga":
        return
    for screen in ("fhd", "hd30", "hd", "svga"):
        for fmt in (("332",) if screen == "svga" else ("111", "332")):
            preferred = screen == "hd30" and fmt == "332"
            if group == "hd30" and not preferred:
                continue
            for mode in ("scope", "imu"):
                features = ["stream" if screen == "fhd" else screen, mode]
                if fmt == "332":
                    features.append("rgb332")
                name = f"{screen}-{mode}-{fmt}"
                yield name, "densebench-stream", features
                if preferred:
                    yield name + "-dual", "densebench-stream", [*features, "multicore"]


def main():
    parser = argparse.ArgumentParser(description="Build HD 30 Hz RGB332 single/dual-core sensor demos by default.")
    parser.add_argument("--uf2", action="store_true", help="also convert with elf2uf2-rs and compare each block")
    group = parser.add_mutually_exclusive_group()
    for flag, help_text in (("wvga", "only WVGA"), ("stream", "all streaming modes"),
                            ("lcd", "only SPI LCDs"), ("all", "all modes")):
        group.add_argument(f"--{flag}", dest="group", action="store_const", const=flag, help=help_text)
    parser.set_defaults(group="hd30")
    parser.add_argument("--objdump", help="path to llvm-objdump for static stack diagnostics")
    args = parser.parse_args()
    output = ROOT / "target"
    output.mkdir(exist_ok=True)
    labels = (ROOT / "crates/embedded/examples/wvga/labels.bin").read_bytes()
    full = (ROOT / "crates/embedded/fonts/k12x10.bin").read_bytes()
    for name, binary, features in variants(args.group):
        base = output / f"densebench-{name}"
        command = ["cargo", "build", "--release", "--locked", "--target", TARGET,
                   "--target-dir", "target", "--bin", binary]
        if features:
            command.extend(["--features", ",".join(features)])
        subprocess.run(command, cwd=HERE, check=True)
        elf = base.with_suffix(".elf")
        shutil.copyfile(HERE / "target" / TARGET / "release" / binary, elf)
        print(base.name, flush=True)
        image = load_image(elf, args.objdump)
        if labels not in image or full in image:
            raise ValueError("Firmware must embed only the selected glyphs")
        if args.uf2:
            uf2 = base.with_suffix(".uf2")
            convert = subprocess.run(["elf2uf2-rs", "convert", "--family", "rp2350-arm-s", elf, uf2],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            if convert.returncode:
                raise RuntimeError(convert.stderr[-1000:].decode("utf-8", errors="replace"))
            compare_uf2(image, uf2)


if __name__ == "__main__":
    main()
