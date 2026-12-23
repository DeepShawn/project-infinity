#!/usr/bin/env python3
"""Turns the two pictures that `cargo run -p inf-game --example icon DIR` renders into icons."""
import sys
from PIL import Image

src, out = sys.argv[1], sys.argv[2]
full, mask = (Image.open(f"{src}/{n}.png").convert("RGB") for n in ("full", "mask"))
for name, size, image in [("icon-512", 512, full), ("icon-192", 192, full), ("icon-180", 180, full), ("icon-maskable", 512, mask)]:
    small = image.resize((size, size), Image.LANCZOS)
    small.quantize(200, dither=Image.Dither.FLOYDSTEINBERG).save(f"{out}/{name}.png", optimize=True)
