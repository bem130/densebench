"""Inspect the board build, optionally checking every elf2uf2-rs block against it."""

import argparse
import re
import struct
import subprocess
from pathlib import Path

FLASH = 0x10000000
RAM = 0x20000000
STACK = RAM + 520 * 1024


def check(condition, message):
    if not condition:
        raise ValueError(message)


def inspect_stack(path, objdump, remaining):
    """Screen for large temporary arrays in the linked Thumb image.

    This is a static diagnostic, not a stack high-water mark. Count direct
    reservations once per instruction, including mutually exclusive functions.
    Interrupt nesting, recursion and dynamic stack allocations are not modeled.
    """
    listing = subprocess.check_output(
        [objdump, "--no-show-raw-insn", "--disassemble", path], encoding="utf-8")
    total = largest = function = 0
    for line in listing.splitlines():
        if line.endswith(">:"):
            function = 0
            continue
        reserve = re.match(r"^\s*[0-9a-f]+:\s+sub(?:w|\.w)?\s+sp,\s*(?:sp,\s*)?#(0x[\da-f]+|\d+)\b", line)
        push = re.match(r"^\s*[0-9a-f]+:\s+(?:v?push(?:\.w)?|stmdb\s+sp!,)\s+\{([^}]+)\}", line)
        if reserve:
            n = int(reserve[1], 0)
        elif push:
            n = 0
            for reg in push[1].split(","):
                reg = reg.strip()
                bounds = re.fullmatch(r"[rds](\d+)-[rds](\d+)", reg)
                count = 1 if not bounds else int(bounds[2]) - int(bounds[1]) + 1
                n += count * (8 if reg.startswith("d") else 4)
        else:
            continue
        total += n
        function += n
        largest = max(largest, function)
    check(total > 0, "no stack allocations found, check llvm-objdump output")
    print(f"Immediate stack reservations: {total:,} B across image, {largest:,} B largest function")
    check(total < remaining, "review stack usage: direct reservations exceed available SRAM")


def load_image(path, objdump=None):
    elf = path.read_bytes()
    check(elf[:6] == b"\x7fELF\x01\x01" and elf[18:20] == b"\x28\x00", "expected ARM ELF32 LE")
    entry, table = struct.unpack_from("<II", elf, 24)
    stride, count = struct.unpack_from("<HH", elf, 42)
    flash = bytearray(4 * 1024 * 1024)
    end = static = 0
    for i in range(count):
        kind, offset, vaddr, addr, size, memory = struct.unpack_from("<6I", elf, table + i * stride)
        if kind != 1:
            continue
        if vaddr >= RAM:
            check(vaddr + memory <= STACK, "SRAM overflow")
            static = max(static, vaddr + memory - RAM)
        if size:
            start = addr - FLASH
            check(0 <= start < start + size <= len(flash), "invalid load segment")
            check(offset + size <= len(elf), "truncated load segment")
            flash[start:start + size] = elf[offset:offset + size]
            end = max(end, start + size)
    stack, reset = struct.unpack_from("<II", flash)
    check(stack == STACK and reset == entry and reset & 1 and FLASH < entry < FLASH + end,
          "invalid vector table")
    block = struct.pack("<5I", 0xFFFFDED3, 0x10210142, 0x1FF, 0, 0xAB123579)
    check(flash[:4096].find(block) in range(0, 4096, 4), "missing Arm Secure IMAGE_DEF")
    remaining = STACK - RAM - static
    print(f"Flash {end:,} B, static SRAM {static:,} B, "
          f"remaining {remaining:,} B ({remaining / (STACK - RAM):.1%}) before stack")
    if objdump:
        inspect_stack(path, objdump, remaining)
    return flash[:end]


def compare_uf2(image, path):
    data = path.read_bytes()
    count = (len(image) + 255) // 256
    check(len(data) == count * 512, "unexpected UF2 size")
    for i in range(count):
        offset = i * 512
        start = i * 256
        header = (0x0A324655, 0x9E5D5157, 0x2000, FLASH + start, 256, i, count, 0xE48BFF59)
        check(struct.unpack_from("<8I", data, offset) == header, f"invalid header {i}")
        check(struct.unpack_from("<I", data, offset + 508)[0] == 0x0AB16F30, f"invalid footer {i}")
        payload = image[start:start + 256].ljust(256, b"\0")
        check(data[offset + 32:offset + 288] == payload, f"payload mismatch {i}")
    print(f"{count} UF2 blocks match ELF")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("uf2", nargs="?", type=Path)
    parser.add_argument("--objdump", help="path to llvm-objdump for static stack diagnostics")
    parser.add_argument("--elf", type=Path,
                        default=Path(__file__).parent / "target/thumbv8m.main-none-eabihf/release/densebench-vga")
    args = parser.parse_args()
    image = load_image(args.elf, args.objdump)
    if args.uf2:
        compare_uf2(image, args.uf2)
