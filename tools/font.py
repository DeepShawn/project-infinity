#!/usr/bin/env python3
"""Cuts the interface font down to the characters the game can show.

Reads every string in the source tree, adds the alphabets of the name generators (those are in
the source too), and subsets Noto Serif SC (SIL Open Font License 1.1).
Usage: tools/font.py [path to NotoSerifCJK-Regular.ttc] [--unifont path/to/unifont.hex]
"""
import argparse
import pathlib
import subprocess
import sys

from fontTools.ttLib import TTFont
if __package__:
    from . import pixel
else:
    import pixel

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", nargs="?", default="/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc")
parser.add_argument("--unifont", type=pathlib.Path, help="also rebuild the offline dot-matrix glyphs")
args = parser.parse_args()
root = pathlib.Path(__file__).resolve().parent.parent
src = args.source
chars = set(map(chr, range(0x20, 0x7F))) | set("·×÷±°²³⁴∞√∑∂∇≈≠≤≥→←↑↓↔∝πθφψωλμΔΩαβγ…—–‘’“”•、。《》「」『』【】（），：；！？％〇①②③④⑤⑥⑦⑧⑨⑩▲▼◆◇○●■□☉☾★☆♪")
for d in ("engine", "game", "platforms", "assets/levels", "assets/scripts"):
    for f in (root / d).rglob("*"):
        # The stand-alone handbook and its search/tests use the browser's
        # system font. Updating an article must not change the engine fonts.
        if f.relative_to(root).as_posix() in {
            "platforms/web/wiki.html", "platforms/web/src/wiki.ts", "platforms/web/src/handbook.ts",
            "platforms/web/tests/wiki.spec.ts",
        }:
            continue
        if f.suffix in {".rs", ".ts", ".html", ".txt", ".lv", ".md"} and not {"target", "node_modules", "dist", "build", "test-results", "playwright-report"}.intersection(f.parts):
            chars |= {c for c in f.read_text("utf-8", "ignore") if ord(c) > 0x7F}
text = root / "target" / "font.txt"
text.parent.mkdir(exist_ok=True)
text.write_text("".join(sorted(chars)), "utf-8")
# Build in target first. A failed subset or incomplete fallback must
# leave the previous set of four published resources intact.
out = text.with_name("infinity.otf")
dest = root / "assets/fonts"
subprocess.run([sys.executable, "-m", "fontTools.subset", src, "--font-number=2", f"--text-file={text}", f"--output-file={out}", "--layout-features=", "--no-hinting", "--desubroutinize", "--name-IDs=0,1,2,13,14", "--drop-tables+=GSUB,GPOS,GDEF,BASE,VORG,vhea,vmtx,DSIG"], check=True)
print(f"{len(chars)} characters, {out.stat().st_size // 1024} KB")

# Web can paint its home screen without waiting for the rest of the lettering.
# Derive both faces from the exact OTF used natively. Keep every sign in the
# first face. The second must contain only characters available as local dots.
with TTFont(out) as font:
    supported = set(font.getBestCmap())
initial = {c for c in supported if not 0x4E00 <= c <= 0x9FFF}
for stem in ("home", "inbox", "settings", "offline", "atlas"):
    path = root / "game/src/app" / (stem + ".rs")
    initial.update(c for c in map(ord, path.read_text("utf-8")) if c in supported)
dots_file = dest / "pixel.bin"
dots = pixel.pack(args.unifont, chars) if args.unifont else dots_file.read_bytes()
count = pixel.check(dots, supported - initial)
print(f"verified {count} dot glyphs, including all {len(supported - initial)} late outlines")
for name, codes in (("opening", initial), ("letters", supported - initial)):
    target = out.with_name(name + ".otf")
    page = text.with_name(name + ".txt")
    page.write_text("".join(map(chr, sorted(codes))), "utf-8")
    subprocess.run([sys.executable, "-m", "fontTools.subset", str(out),
                    f"--text-file={page}", f"--output-file={target}",
                    "--layout-features=", "--no-hinting", "--desubroutinize",
                    "--name-IDs=0,1,2,13,14"], check=True)
    with TTFont(target) as face:
        if set(face.getBestCmap()) != codes:
            raise ValueError(name + " cannot reproduce original code points")
    print(f"{name} {len(codes)} characters, {target.stat().st_size} bytes")

for asset in [out, out.with_name("opening.otf"), out.with_name("letters.otf")]:
    path = dest / asset.name
    data = asset.read_bytes()
    if not path.is_file() or path.read_bytes() != data:
        path.write_bytes(data)
if args.unifont and (not dots_file.is_file() or dots_file.read_bytes() != dots):
    dots_file.write_bytes(dots)
