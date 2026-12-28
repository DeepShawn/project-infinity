"""Validate the Vulkan atlas experiment from raw allocation reports."""
import argparse
import json
from pathlib import Path
import re

ORDER = (256, 512, 1024, 512, 256, 1024, 1024, 256, 512)
FIELDS = "round,side,sky,depth,charts,trim_sky,trim_depth,trim_charts,idle_sky,idle_depth,idle_charts"


def check(condition, why):
    if not condition:
        raise ValueError(why)


def read(raw, release):
    lines = raw.splitlines()
    check(len(lines) == 2 + len(ORDER), "expected nine complete cycles")
    check(re.fullmatch(r"backend Vulkan \S.*", lines[0]), "missing Vulkan adapter")
    check(lines[1] == FIELDS, "wrong columns")
    rows = []
    # Five mip levels of RGBA8 at 384 × 192; the measured report can
    # include more than the useful payload, depending on driver alignment.
    maps = 24 * 4 * sum((384 >> n) * (192 >> n) for n in range(5))
    for i, (row, size) in enumerate(zip(lines[2:], ORDER)):
        check(re.fullmatch(r"[0-9]+(,[0-9]+){10}", row), "malformed byte counts")
        data = tuple(map(int, row.split(",")))
        check(data[:2] == (i, size), "wrong cycle or face size")
        sky, depth, charts = before = data[2:5]
        check(sky >= 6 * size * size * 4, "missing sky")
        check(depth >= 2 * size * size, "missing depth")
        check(charts >= maps, "incomplete map array")
        wanted = (0, 0, 0) if release else before
        check(data[5:8] == wanted, "unexpected trim result")
        check(data[8:] == wanted, "empty frame changed the atlas")
        rows.append((before, data[5:8], data[8:]))
    return lines[0][8:], rows


def compare(old, new):
    left, prior = read(old, False)
    right, now = read(new, True)
    check(left == right, "different Vulkan devices")
    # The two builds must request comparable sizes, allowing for driver alignment.
    for (a, _, _), (b, _, _) in zip(prior, now):
        check(all(abs(x - y) <= 65536 for x, y in zip(a, b)), "payload changed")
    report = {}
    for side in sorted(set(ORDER)):
        cases = [i for i, d in enumerate(ORDER) if d == side]
        report[str(side)] = dict(
            previousAfter=[sum(prior[i][1]) for i in cases],
            currentBefore=[sum(now[i][0]) for i in cases],
            currentAfter=[sum(now[i][1]) for i in cases],
            currentIdle=[sum(now[i][2]) for i in cases],
        )
    return dict(adapter=left, samples=report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, help="directory containing was.csv and now.csv")
    root = parser.parse_args().path
    print(json.dumps(compare((root / "was.csv").read_text(), (root / "now.csv").read_text()), indent=2))
