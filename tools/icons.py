#!/usr/bin/env python3
"""Turns the pictures that `cargo run -p inf-game --example icon DIR` renders into icons: `icons.py DIR [REPOSITORY]`."""
import os
import sys
from PIL import Image

src, root = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "."
full, mask, layer = (Image.open(f"{src}/{n}.png").convert("RGB") for n in ("full", "mask", "layer"))


def put(image, size, path):
    os.makedirs(os.path.dirname(f"{root}/{path}"), exist_ok=True)
    small = image.resize((size, size), Image.LANCZOS)
    small.quantize(200, dither=Image.Dither.FLOYDSTEINBERG).save(f"{root}/{path}", optimize=True)


# The web edition, and what a home screen makes of it.
for name, size, image in [("icon-512", 512, full), ("icon-192", 192, full), ("icon-180", 180, full), ("icon-maskable", 512, mask)]:
    put(image, size, f"platforms/web/public/icons/{name}.png")
# Windows, and window corners everywhere.
put(full, 128, "assets/icon/icon-128.png")
full.save(f"{root}/assets/icon/infinity.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
# Apple wants one large picture without transparency, and rounds its corners by itself.
os.makedirs(f"{root}/platforms/ios/App/Assets.xcassets/AppIcon.appiconset", exist_ok=True)
mask.resize((1024, 1024), Image.LANCZOS).save(f"{root}/platforms/ios/App/Assets.xcassets/AppIcon.appiconset/icon.png", optimize=True)
# Android cuts any shape out of the middle two thirds of a larger picture.
for name, scale in [("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)]:
    put(layer, int(108 * scale), f"platforms/android/app/src/main/res/mipmap-{name}/icon_layer.png")
