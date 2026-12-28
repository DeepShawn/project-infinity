"""Rebuild the listening chambers using exact rational squared distances.

The two mouths are axis aligned. Work in world coordinates with fractional
displacements. This does not invoke the Rust ray tracer, gate matrices, or
floating point rounding. The input must include every lattice site and every
legal listening array in canonical order, exactly once.
"""
from collections import Counter
from fractions import Fraction as Q
from itertools import product
import json
import math
import sys


def tick(square):
    """Nearest-even is immaterial here. No measurement lies on a half tick."""
    n = square * Q(4000**2, 343**2)
    a = math.isqrt(n.numerator // n.denominator)
    if 4 * n == (2*a + 1)**2:
        raise ValueError("Timing falls exactly between two ticks")
    return a + (4 * n > (2*a + 1)**2)


def microphones(stage):
    ports = [(0,)*i + (j,) + (0,)*(3-i)
             for i in range(4) for j in (4, -4)]
    if stage == 0:
        return ports[:4]
    if stage == 2:
        ports[-2:] = [(2, -2, Q(3, 2), 0), (-2, 2, Q(-3, 2), 0)]
    return ports


def branch(source, mic, side, turn):
    # Normal travel is a metres here, k*b metres in the other room.
    # The two lateral displacements share a slope after unfolding.
    x, y, z, w = source
    i, j, h, l = mic
    a = 6 - side*h
    k = Q(1) if side < 0 else Q(1, 2)
    if side > 0 and turn:
        b = (4-w)/k
        unfolded = (z/k, y/k, -x/k)
    else:
        b = (4-side*z)/k
        unfolded = (-x/k, y/k, w/k)
    offset = 0
    for start, end in zip((i, j, l), unfolded, strict=True):
        # Reject lines that miss either edge of the finite square aperture.
        if 2*abs(start*b + end*a) > 5*(a+b):
            return None
        offset += (end-start)**2
    return (a+k*b)**2 * (1 + offset/(a+b)**2)


def events(stage, turn, sites):
    output = []
    misses = 0
    for source in sites:
        row = []
        for mic in microphones(stage):
            if stage < 2:
                square = sum((t-u)**2 for t, u in zip(source, mic, strict=True))
            else:
                via = [branch(source, mic, s, turn) for s in (-1, 1)]
                misses += via.count(None)
                square = min(v for v in via if v is not None)
            row.append(tick(square))
        output.append(tuple(row) + (0,)*(8-len(row)))
    return output, misses


def reference():
    counts = []
    for stage, turn in [(0, 0), (1, 0), (2, 0), (2, 1)]:
        budget = [2, 4, 2][stage]
        ports = len(microphones(stage))
        sites = ([(x, y, 0, 0) for y, x in product(range(-2, 3), repeat=2)]
                 if stage == 0 else
                 [tuple(reversed(p)) for p in product(range(-1, 2), repeat=4)])
        rows, misses = events(stage, turn, sites)
        yield ("field", stage, turn, len(sites), ports, budget)
        for site, row in zip(sites, rows, strict=True):
            yield ("at", *site, *row)
        best, valid = 0, 0
        wins = []
        for mask in range(1 << ports):
            if mask.bit_count() > budget:
                continue
            valid += 1
            active = [i for i in range(ports) if mask & (1 << i)]
            exact = Counter(tuple(row[i] for i in active) for row in rows)
            best = max(best, len(exact))
            single = sum(x == 1 for x in exact.values())
            if single == len(sites):
                wins.append(mask)
            yield ("set", mask, len(exact), single, int(single == len(sites)))
        counts.append(dict(stage=stage, turn=bool(turn), samples=ports*len(sites),
                           misses=misses, best=best, subsets=valid, winning=wins,
                           unique_records=len(wins)*len(sites)))
    return counts


def check(stream):
    expected = reference()
    n = 0
    while True:
        try:
            row = next(expected)
        except StopIteration as end:
            if stream.read(1):
                raise ValueError("Trailing rows")
            return dict(lines=n, fields=end.value)
        n += 1
        text = stream.readline(200).rstrip("\r\n")
        if text != " ".join(map(str, row)):
            raise ValueError(f"Line {n} expected {row}, received {text!r}")


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin), indent=2))
