"""Pack k12x10 glyphs and select the characters used by a firmware or document."""
import argparse
import hashlib
from pathlib import Path
import re
import tarfile

ROOT = Path(__file__).resolve().parents[1]
FONTS = ROOT / "crates/embedded/fonts"
EXAMPLES = ROOT / "crates/embedded/examples/wvga"
TABLE = FONTS / "k12x10.bin"
LABELS = EXAMPLES / "labels.bin"
ARCHIVE_SHA256 = "cd08ec21f1041f9afb7e8b26df96c9365bad0c596c506944317a89bd2b730422"
RECORD = 17


def character(code, width):
    if width == 6:
        return bytes([code]).decode("shift_jis") if 0xa1 <= code <= 0xdf else None
    row, col = divmod(code, 256)
    if row == 0x2d:  # JIS row 13 uses NEC special characters in this file.
        return bytes([0x87, col + 0x1f + (col >= 0x60)]).decode("cp932")
    return bytes([row + 128, col + 128]).decode("euc_jp")


def pack(archive):
    if hashlib.sha256(archive.read_bytes()).hexdigest() != ARCHIVE_SHA256:
        raise ValueError("Expected k12x10bdf.tar.gz from https://z.apps.atjp.jp/k12x10/")
    glyphs = {}
    with tarfile.open(archive, "r:gz") as fonts:
        for width in (6, 12):
            bdf = fonts.extractfile(f"k12x10bdf/k{width}x10.bdf").read().decode("ascii")
            for block in bdf.split("STARTCHAR ")[1:]:
                code = int(block.split("ENCODING ")[1].splitlines()[0])
                ch = character(code, width)
                if not ch:
                    continue
                lines = block.split("BITMAP\n")[1].split("ENDCHAR")[0].splitlines()
                if len(lines) != 10 or f"BBX {width} 10 0 -1\n" not in block:
                    raise ValueError(ch)
                # One bit per column, leftmost pixel first. Pack two rows in three bytes.
                bits = 0
                for y, line in enumerate(lines):
                    row = f"{int(line, 16):0{len(line)*4}b}"[:width]
                    bits |= int(row[::-1], 2) << (12*y)
                glyphs.setdefault(ord(ch), bits.to_bytes(15, "little"))
    return b"".join(c.to_bytes(2, "little") + glyphs[c] for c in sorted(glyphs))


def subset(data, text):
    chars = {ord(c) for c in text if ord(c) > 127}
    output = bytearray()
    for i in range(0, len(data), RECORD):
        code = int.from_bytes(data[i:i+2], "little")
        if code in chars:
            chars.remove(code)
            output.extend(data[i:i+RECORD])
    if chars:
        raise ValueError("Missing glyphs: " + "".join(map(chr, sorted(chars))))
    return output


def write(path, data, check):
    if check:
        if path.read_bytes() != data:
            raise ValueError(f"Outdated font: {path}")
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    print(f"{path.name}: {len(data)//RECORD} glyphs, {len(data)} bytes")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bdf", type=Path, help="reconstruct the full table from the author's BDF archive")
    parser.add_argument("--check", action="store_true", help="compare without writing")
    parser.add_argument("--text", type=Path, help="UTF-8 text containing the required characters")
    parser.add_argument("--output", type=Path, help="destination for --text")
    args = parser.parse_args()
    if bool(args.text) != bool(args.output):
        parser.error("Specify --text and --output together")
    if args.bdf:
        data = pack(args.bdf)
        write(TABLE, data, args.check)
    else:
        data = TABLE.read_bytes()
    if args.text:
        text = args.text.read_text(encoding="utf-8")
    else:
        # The example uses plain string literals for all labels.
        text = "".join(label for name in ("scope.rs", "trace.rs", "signals.rs", "../lcd/monitor.rs")
                       for label in re.findall(r'"([^"\n]*)"', (EXAMPLES / name).read_text(encoding="utf-8")))
    write(args.output or LABELS, subset(data, text), args.check)


if __name__ == "__main__":
    main()
