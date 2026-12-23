#!/usr/bin/env python3
"""Packs the dot-matrix letters of the little screen: GNU Unifont, used under the SIL Open Font License 1.1.

Holds the characters of the interface and the first level of GB 2312, 3755 of the commonest
Chinese characters, so that a player can write what they like. The file: a count, the codes in
order, then sixteen rows of sixteen dots for each; before that 95 half-wide ASCII letters.
Usage: tools/pixel.py path/to/unifont.hex
"""
import pathlib, struct, sys

root = pathlib.Path(__file__).resolve().parent.parent
rows = {}
for line in open(sys.argv[1], encoding="ascii"):
    code, bits = line.strip().split(":")
    rows[int(code, 16)] = bits
want = {ord(c) for c in (root / "target/font.txt").read_text("utf-8")} if (root / "target/font.txt").exists() else set()
for hi in range(0xB0, 0xD8):
    for lo in range(0xA1, 0xFF):
        try: want.add(ord(bytes([hi, lo]).decode("gb2312")))
        except UnicodeDecodeError: pass
wide = sorted(c for c in want if 0x7F <= c < 0x10000 and c in rows)
out = bytearray()
for c in range(0x20, 0x7F): out += bytes.fromhex(rows[c])
out += struct.pack("<H", len(wide))
for c in wide: out += struct.pack("<H", c)
for c in wide:
    b = rows[c]
    # Narrow signs stand in the middle of their square.
    out += bytes.fromhex(b) if len(b) == 64 else b"".join(struct.pack(">H", int(b[i:i + 2], 16) << 4) for i in range(0, 32, 2))
p = root / "assets/fonts/pixel.bin"
p.write_bytes(out)
print(f"{len(wide)} characters, {len(out) // 1024} KB")
