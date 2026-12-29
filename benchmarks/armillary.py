#!/usr/bin/env python3
"""Rebuild every 24-cell walk in the four games without the Rust recurrence.

cargo run --locked --quiet -p inf-game --example armillary | python3 benchmarks/armillary.py

Readers may supply the stream to verify() for negative controls. Codes are
base 24 numbers. Length is explicit so that initial zeroes cannot disappear.
"""
from itertools import combinations, product
import json
import math
import sys


def check(ok, msg):
    if not ok:
        raise ValueError(msg)


def dot(x, y):
    return sum(a * b for a, b in zip(x, y))


def ring(initial):
    # Four consecutive reflections of F4, composed in reverse order
    # to make the orbit advance clockwise on the drawing.
    point = initial
    for _ in range(12):
        yield point
        for normal in [(0, 1, -1, 0), (0, 0, 1, -1), (0, 0, 0, 1), (1, -1, -1, -1)]:
            dist = 2 * dot(point, normal)
            div = dot(normal, normal)
            check(dist % div == 0, "reflection left the root lattice")
            point = tuple(x - (dist // div) * n for x, n in zip(point, normal))
    check(initial == point, "open ring")


def geometry():
    roots = list(ring((1, 1, 0, 0))) + list(ring((0, 1, 0, 1)))
    check(set(roots) == {p for p in product([-1, 0, 1], repeat=4) if dot(p, p) == 2},
          "wrong vertices")
    roads = [[j for j, q in enumerate(roots) if dot(p, q) == 1] for p in roots]
    check(all(len(row) == 8 for row in roads), "wrong valency")
    points = [[x / math.sqrt(2) for x in row] for row in roots]
    return points, roads


def rotation(p, q):
    """Rodrigues rotation in span{p,q}, identity on its complement."""
    ids = range(4)
    k = [[q[i] * p[j] - p[i] * q[j] for j in ids] for i in ids]
    cols = list(zip(*k))
    c = dot(p, q)
    return [[int(i == j) + k[i][j] + dot(k[i], cols[j]) / (1 + c)
             for j in ids] for i in ids]


def apply(matrix, v):
    x, y, z, w = v
    return tuple(a * x + b * y + c * z + d * w for a, b, c, d in matrix)


class Reader:
    def __init__(self, source):
        self.stream = iter(source)
        self.line = 0
        self.advance()

    def advance(self):
        line = next(self.stream, None)
        self.line += 1
        check(line is None or (0 < len(line) <= 256 and line.strip()), "invalid row")
        self.row = line.split() if line is not None else []

    def pop(self, kind, count):
        row = self.row
        check(len(row) == count + 1 and row[0] == kind, f"expected {kind} at {self.line}")
        self.advance()
        return row[1:]


# These are comparison walks for the four target directions, not the
# solutions to compare. Every other trajectory is also propagated.
REFERENCE = [
    (1, 11, 0),
    (2, 3, 12, 0),
    (1, 2, 0, 12, 14, 0),
    (1, 3, 5, 16, 23, 0),
]


def experiment(data, stage, roads, rotations):
    reference = REFERENCE[stage]
    depth = len(reference)
    check(list(map(int, data.pop("T", 2))) == [stage, depth], "wrong stage or depth")
    initial = (-1, 1, 0, 0)
    goal = initial
    for edge in zip((0,) + reference, reference):
        goal = apply(rotations[edge], goal)
    max_error = 0.0
    walks = returns = hits = 0
    guidance = 0
    closest = math.inf

    def follow(port, arrow, step, code):
        nonlocal walks, returns, hits, guidance, closest, max_error
        if step == depth:
            walks += 1
            path, a, b, c, d, met = map(int, data.pop("R", 6))
            check(path == code, "wrong, reordered or missing walk")
            raw = a, b, c, d
            # Scale in root units: one unit arrow has norm sqrt(2).
            error = math.dist(arrow, [v / 3**depth for v in raw]) / math.sqrt(2)
            max_error = max(max_error, error)
            check(error < 1e-12, "wrong transported arrow")
            aligned = False
            if port == 0:
                returns += 1
                distance = math.dist(arrow, goal)
                aligned = distance < 1e-11
                if not aligned:
                    angle = 2 * math.asin(min(1, distance / math.sqrt(8)))
                    closest = min(closest, math.degrees(angle))
            check(met == int(aligned), "wrong verdict")
            hits += aligned
            return int(aligned)
        # A prefix can have no children at all when hop three must
        # return home. Read a row for these dead ends as well.
        n, k, mask, choices = map(int, data.pop("G", 4))
        check((step, code) == (n, k), "invalid prefix")
        guide = [mask, choices]
        guidance += int(choices > 0)
        ways = viable = 0
        for b in roads[port]:
            if stage == 2 and step == 2 and b != 0:
                continue
            count = follow(b, apply(rotations[port, b], arrow), step + 1, code * 24 + b)
            ways += count
            if count:
                viable |= 1 << b
        check(guide == [viable, ways], "wrong guidance")
        return ways

    count = follow(0, initial, 0, 0)
    check(count and count == hits and math.isfinite(closest), "missing solutions or controls")
    return dict(hops=depth, walks=walks, closed=returns, hits=hits, viablePrefixes=guidance,
                closestWrongDegrees=round(closest, 7), errorBelow1eMinus12=max_error < 1e-12)


def verify(stream):
    data = Reader(stream)
    points, roads = geometry()
    drawing = []
    turns = {}
    for i, p in enumerate(points):
        k, bits, *numbers = data.pop("P", 8)
        check(int(k) == i and int(bits) == sum(1 << j for j in roads[i]), "wrong vertex or neighbours")
        values = list(map(float, numbers))
        check(math.dist(p, values[:4]) < 1e-12, "wrong 4D position")
        r = 1 if i < 12 else math.sqrt(0.5)
        angle = (i % 12 + int(i >= 12)/2) * math.pi/6
        check(math.dist(values[4:], (r*math.cos(angle), r*math.sin(angle))) < 1e-12,
              "wrong finger target")
        drawing.append(values[4:])
        for j in roads[i]:
            turns[i, j] = rotation(p, points[j])
            check(math.dist(apply(turns[i, j], p), points[j]) < 1e-13, "bad control rotation")
    separation = min(math.dist(p, q) for p, q in combinations(drawing, 2))
    stages = [experiment(data, i, roads, turns) for i in range(len(REFERENCE))]
    check(not data.row, "excess rows")
    return dict(vertices=len(points), arcs=len(turns)//2, targetSpacingR=round(separation, 9), stages=stages)


if __name__ == "__main__":
    print(json.dumps(verify(sys.stdin), indent=2))
