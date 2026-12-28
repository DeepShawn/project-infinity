#!/usr/bin/env python3
"""GNU Unifont dots for the little screen, under SIL Open Font License 1.1.

Store 95 half-wide ASCII signs, then a count, sorted BMP code points, and
sixteen rows of sixteen dots per glyph. Include GB 2312 level one so a
player can also write characters outside the current interface.
"""
from pathlib import Path
import struct
import sys

ASCII = 95 * 16


def pack(source, chars):
    want = set(map(ord, chars)) | set(range(0x20, 0x7F))
    for hi in range(0xB0, 0xD8):
        for lo in range(0xA1, 0xFF):
            try:
                want.add(ord(bytes([hi, lo]).decode("gb2312")))
            except UnicodeDecodeError:
                pass
    rows = {}
    with Path(source).open(encoding="ascii") as lines:
        for line in lines:
            code, bits = line.strip().split(":")
            c = int(code, 16)
            if c not in want or c >= 0x10000:
                continue
            data = bytes.fromhex(bits)
            if c in rows or len(data) not in (16, 32) or (c < 0x7F and len(data) != 16):
                raise ValueError(f"Invalid Unifont glyph U+{c:04X}")
            rows[c] = data
    wide = sorted(c for c in rows if c >= 0x7F)
    out = bytearray()
    for c in range(0x20, 0x7F):
        if c not in rows:
            raise ValueError(f"Missing ASCII glyph U+{c:04X}")
        out += rows[c]
    out += struct.pack("<H", len(wide))
    for c in wide:
        out += struct.pack("<H", c)
    for c in wide:
        # Narrow signs stand in the middle of their square.
        b = rows[c]
        out += b if len(b) == 32 else b"".join(struct.pack(">H", row << 4) for row in b)
    return bytes(out)


def check(data, required):
    """Every late outline needs a readable substitute before download."""
    if len(data) < ASCII + 2:
        raise ValueError("Missing Unifont header")
    count, = struct.unpack_from("<H", data, ASCII)
    if len(data) != ASCII + 2 + 34 * count:
        raise ValueError("Truncated or extended Unifont data")
    codes = struct.unpack_from(f"<{count}H", data, ASCII + 2)
    if tuple(sorted(set(codes))) != codes or (codes and codes[0] < 0x7F):
        raise ValueError("Unsorted or duplicate Unifont characters")
    shapes = ASCII + 2 + 2 * count
    supplied = {c for i, c in enumerate(codes)
                if any(data[shapes + 32*i:shapes + 32*(i+1)])}
    missing = set(required) - supplied
    if missing:
        names = " ".join(f"{chr(c)} U+{c:04X}" for c in sorted(missing))
        raise ValueError(f"Missing dot glyphs {names}. Run tools/font.py --unifont path/to/unifont.hex")
    return count


if __name__ == "__main__":
    root = Path(__file__).resolve().parent.parent
    # Standalone packing remains available for a previously generated subset.
    # Avoid silently replacing the interface with just the common characters.
    chars = (root / "target/font.txt").read_text("utf-8")
    data = pack(sys.argv[1], chars)
    count = check(data, ())
    path = root / "assets/fonts/pixel.bin"
    if not path.is_file() or path.read_bytes() != data:
        path.write_bytes(data)
    print(f"{count} characters, {len(data) // 1024} KB")
