"""Independent check using a signed polygon sum and actual slider coordinates.

cargo run --locked -q -p inf-game --example righting | python3 benchmarks/righting.py
"""
from collections import defaultdict
from math import cos, sin, radians, sqrt, pi, isfinite
import json
import sys

# heading in degrees, available strokes, blocked vertices
QUESTS = [(4.5, 4, ()), (-9., 6, ()), (22.5, 10, (7, 17)),
          (-31.5, 12, (3, 6, 12, 19)), (49.5, 16, (2, 15, 18))]
R2 = [1/4, 7/13, 1, 13/7, 4]
N = 5


def moves(p, blocked):
    x, y = p % N, p // N
    for q in range(25):
        if q not in blocked and abs(x - q % N) + abs(y - q // N) == 1:
            yield q


def shift(p, q, cross):
    # Cross products on the polygon from the origin to the current point.
    # The final segment to (0,0) contributes zero.
    return q, cross + (p % N) * (q // N) - (q % N) * (p // N)


def heading(p, cross):
    x, y = p % N, p // N
    assert (cross + x * y) % 2 == 0
    area = (cross + x * y) // 2
    return 4 * y + 3 * area, area


def graph(i):
    """Count complete walks, with multiplicity. Work backwards from every
    open frontier, using previously computed suffix lengths to score moves."""
    target, limit, off = QUESTS[i]
    at = {(0, 0): 1}
    layers = []
    wins = defaultdict(int)
    for n in range(limit + 1):
        layer = {}
        upcoming = defaultdict(int)
        for (p, c), count in at.items():
            ticks, area = heading(p, c)
            won = p == 0 and abs(1.5 * ticks - target) <= .4
            if won:
                wins[n] += count
            edges = {}
            if not won and n < limit:
                for q in moves(p, off):
                    next_state = shift(p, q, c)
                    upcoming[next_state] += count
                    edges[q] = next_state
            layer[p, c] = (ticks, area, int(won), edges)
        layers.append(layer)
        at = upcoming
    records = {}
    suffix = {}
    for n in range(limit, -1, -1):
        computed = {}
        for (p, c), (ticks, area, won, edges) in layers[n].items():
            allowed = {q: 1 + suffix[e] for q, e in edges.items() if e in suffix}
            left = 0 if won else min(allowed.values(), default=-1)
            if left >= 0:
                computed[p, c] = left
            best = {q for q, length in allowed.items() if length == left}
            records[i, n, p, ticks] = (area, won, left, best or {-1}, sum(1 << q for q in edges))
        suffix = computed
    if min(wins) != limit:
        raise ValueError("stroke budget no longer minimal")
    return records, wins[limit]


def position(p, q, t):
    x, y = p % N, p // N
    fraction = [v / (1 + v) for v in R2]
    # The hull reached the origin vertex of this edge by first extending
    # the weights, then moving the hinge by 30 degrees per vertical step.
    s = t * t * (3 - 2 * t)
    k = fraction[x] + (fraction[q % N] - fraction[x]) * s
    r = sqrt(k / (1 - k))
    angle = radians(30 * (y + (q // N - y) * s))
    theta = angle * fraction[x]
    arm = theta + pi / 2 - angle
    return theta, r * sin(arm), -r * cos(arm)


def physical(p, q, it):
    t = it / 32
    theta, x, y = position(p, q, t)
    e = 1e-5
    lo = position(p, q, t - e)
    hi = position(p, q, t + e)
    spin, vx, vy = ((a - b)/(2*e) for a, b in zip(hi, lo))
    return theta, x, y, spin, x * vy - y * vx, (spin**2 + vx**2 + vy**2) / 2


def check(lines):
    physics = {(i, j, t) for i in range(25) for j in moves(i, ()) for t in range(33)}
    boards = set(range(len(QUESTS)))
    expected = {}
    solutions = []
    for i in boards:
        states, wins = graph(i)
        expected.update(states)
        solutions.append(wins)
    total = len(expected)
    samples = len(physics)
    marked = 0
    dead = 0
    for line in lines:
        kind, *data = line.split()
        if kind == "Q":
            i, target, steps, blocked = data
            i = int(i)
            boards.remove(i)
            a, n, b = QUESTS[i]
            if (float(target), int(steps), int(blocked)) != (a, n, sum(1 << q for q in b)):
                raise ValueError(f"altered quest {line}")
        elif kind == "P":
            p, q, step = map(int, data[:3])
            physics.remove((p, q, step))
            row = list(map(float, data[3:]))
            theory = physical(p, q, step)
            if len(row) != 6 or not all(isfinite(x) and abs(x-y) < tol
                    for x, y, tol in zip(row, theory, [1e-11]*3 + [1e-8]*3)):
                raise ValueError(f"physical mismatch {line}")
            if abs(row[3]+row[4]) > 1e-13 or (row[5] == 0) != (step in (0, 32)):
                raise ValueError(f"motion mismatch {line}")
        elif kind == "V":
            i, n, p, ticks, area, solved, left, clue, mask = map(int, data)
            a, win, distance, possible, ways = expected.pop((i, n, p, ticks))
            if (area, solved, left, mask) != (a, win, distance, ways) or clue not in possible:
                raise ValueError(f"incorrect route or suggestion {line}")
            marked += clue >= 0
            dead += left < 0
        else:
            raise ValueError("unknown record")
    if expected or boards or physics:
        raise ValueError("incomplete output")
    return dict(mechanismSamples=samples, reachableStates=total, directedHints=marked,
                unreachableSuffixes=dead, shortestSolutions=solutions)


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin), sort_keys=True))
