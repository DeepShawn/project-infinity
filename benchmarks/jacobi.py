"""Check every legal burn against the off-line inertial reference.

Recompute with benchmarks/jacobi_inertial.py if the launch set changes.
No SciPy, file parsing or expected trajectories are used by the game.
"""
import csv
import json
import math
import pathlib
import sys
from collections import Counter


def compare(rust, oracle):
    if not __debug__:
        raise RuntimeError("reference checks require assertions")
    ends, events, peaks = Counter(), Counter(), Counter()
    columns = "time gate fly exit left back visit x y u v".split()
    assert list(oracle.fieldnames) == ["speed", "angle", "end", *columns]
    assert list(rust.fieldnames) == [*oracle.fieldnames, "drift"]
    count = 0
    for i, (a, b) in enumerate(zip(rust, oracle, strict=True)):
        key = (60 + 2 * (i // 72), (i % 72) * 5)
        for row in (a, b):
            assert None not in row and None not in row.values(), (key,row)
            assert (int(row["speed"]), int(row["angle"])) == key, (key, row)
            assert all(math.isfinite(float(x)) for x in row.values()), (key,row)
        assert a["end"] == b["end"], key
        ends[a["end"]] += 1
        assert 0 <= float(a["drift"]) < 1e-8, key
        peaks["drift"] = max(peaks["drift"], float(a["drift"]))
        for k in columns:
            x, y = float(a[k]), float(b[k])
            if k in columns[:7]:
                assert (x == 0) == (y == 0), (key, k, x, y)
                assert 0 <= x <= float(a["time"]) <= 6
                events[k] += x > 0
                group, tol = "time", 1e-8
            elif k in ("x", "y"):
                group, tol = "position", 2e-8
            else:
                group, tol = "velocity", 6e-8
            assert abs(x - y) < tol, (key, k, x, y)
            peaks[group] = max(peaks[group], abs(x - y))
        count += 1
    assert count == 2376
    return dict(count=count, ends=ends, events=events, max_error=peaks)


if __name__ == "__main__":
    with pathlib.Path(__file__).with_name("jacobi.csv").open() as reference:
        print(json.dumps(compare(csv.DictReader(sys.stdin), csv.DictReader(reference)), sort_keys=True))
