"""Verify both rendering paths and recompute medians from interleaved runs.

Input files are filtered stdout, in execution order, for the two Rust tests
described in docs/research/flare.md. No performance ratio is a pass condition.
"""
from pathlib import Path
from statistics import median
import json
import math
import re
import sys


def require(ok, where):
    if not ok:
        raise ValueError(where)


def times(row, length):
    values = json.loads(row)
    require(type(values) is list and len(values) == length, "sample count")
    require(all(type(v) in (float, int) and math.isfinite(v) and v > 0 for v in values), "elapsed")
    return values


def readback(text, backend):
    rows = iter(text.splitlines())

    def take(pattern):
        line = next(rows, "")
        match = re.fullmatch(pattern, line)
        require(match, f"expected {pattern}, read {line}")
        return match.groups()

    order = ["false", "true"] * 3
    gpu = None
    reference = []
    totals = []
    for forced in order:
        name, = take(r"Clash " + backend + r" (.+)")
        if not gpu:
            gpu = name
        require(name == gpu, "adapter changed")
        take("Clash forced first " + forced)
        frames = []
        for i in range(10):
            digest, colors = take(f"Clash frame {i}" + r" hash ([0-9a-f]{16}) specks 602 colors (\d+) changed 0")
            require(30 < int(colors) <= 180 * 360, "blank or wrong dimensions")
            frames.append(digest)
        if not reference:
            reference = frames
            require(len(set(frames)) == 10, "stalled simulation")
        require(reference == frames, "different universe")
        data, = take(r"Clash elapsed ms, nine warm frames \[skip, force\] (.+)")
        totals.append(times(data, 2))

    driver, = take(backend + r" / (.+)")
    require(driver == gpu, "corona adapter changed")
    corona = {}
    for key in ["distant", "middle", "close", "edges"]:
        colors, = take(f"corona {key}" + r" colors (\d+) different pixels 0")
        require(100 < int(colors) <= 256 * 192, "star image")
        a, b = take(f"readback {key}" + r" \[current, reference\] ms \[(\[[^\]]+\]), (\[[^\]]+\])\]")
        corona[key] = [round(median(times(t, 8)), 2) for t in [a, b]]
    require(next(rows, None) is None, "unexpected extra samples")
    return dict(gpu=gpu, frames=reference, skyMs=[round(median(t), 2) for t in zip(*totals)],
                coronaMs=corona)


def summarize(root):
    results = {api: readback((root / f"{api.lower()}.txt").read_text(), api)
               for api in ["Vulkan", "Gl"]}
    # Universe summaries agree across adapters here. Pixel comparisons are
    # always within the same adapter, including its own colour format.
    require(results["Vulkan"]["frames"] == results["Gl"]["frames"], "simulation diverged")
    return results


if __name__ == "__main__":
    print(json.dumps(summarize(Path(sys.argv[1])), indent=2))
