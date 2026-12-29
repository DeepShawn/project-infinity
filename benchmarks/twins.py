#!/usr/bin/env python3
"""All 24 starting ports, using 4D rotations and a search for the right clues.

cargo run --quiet --locked -p inf-game --example twins | python3 benchmarks/twins.py
"""
import json
import math
import sys
from collections import Counter
if __package__:
    from .armillary import check, geometry, rotation, apply
else:
    from armillary import check, geometry, rotation, apply

WORLD, ROADS = geometry()
ROTATE = {(p, q): rotation(WORLD[p], WORLD[q]) for p in range(24) for q in ROADS[p]}


def basis(home):
    p = WORLD[home]
    live = [i for i, x in enumerate(p) if x]
    spare = [i for i, x in enumerate(p) if not x]
    i, j = live
    initial = [0.] * 4
    initial[i], initial[j] = -p[i], p[j]

    def local(v):
        return tuple(math.copysign(1, p[k]) * v[k] for k in live) + tuple(v[k] for k in spare)
    return initial, local


def choices(path):
    home = path[0]
    dark = set(path[1:3]) if len(path) >= 4 else set()
    if len(path) == 7:
        return [], dark
    if len(path) in (3, 6):
        return [home], dark
    return [port for port in ROADS[path[-1]] if port in ROADS[home] and port not in dark], dark


def truth(path):
    arrow, local = basis(path[0])
    for a, b in zip(path, path[1:]):
        arrow = apply(ROTATE[a, b], arrow)
    z = local(arrow)
    n = [-math.sqrt(.5), math.sqrt(.5), 0, 0]
    x = math.dist(z, n)
    angle = math.degrees(2 * math.asin(min(1., x / 2))) if path[-1] == path[0] else None
    return z, angle


def mask(ports):
    return sum(1 << i for i in ports)


def verify(stream):
    rows = iter(stream)
    seen = Counter()
    winners = Counter()
    err = 0.
    missed = 180.
    hints = 0

    def walk(path):
        nonlocal err, missed, hints
        step, home = len(path) - 1, path[0]
        seen[step] += 1
        raw = next(rows, '').split()
        check(len(raw) == 14, ('missing prefix', path))
        port, moves, blocked, clue, passed, scale, *parts = map(int, raw[:-1])
        theta = float(raw[-1])
        offer, dark = choices(path)
        check(port == path[-1] and blocked == mask(dark) and mask(offer) == moves, ('ports', path))
        check(scale == 3 ** step, ('scale', path))
        v, angle = truth(path)
        check(math.isfinite(theta), ('angle', path))
        delta = math.dist(v, [x / (scale * math.sqrt(2)) for x in parts[:4]])
        check(delta < 4e-12, ('arrow', path))
        err = max(delta, err)
        _, local = basis(home)
        a, b, c, d = [round(x * math.sqrt(2)) for x in local(WORLD[port])]
        expected = [0, 0, 0] if port == home else [b - a, c + d, c - d]
        check(parts[4:] == expected, ('cube', path))
        ok = False
        if angle is not None:
            check(abs(theta - angle) < 3e-10, ('angle', path))
            ok = step == 6 and angle < 1e-8
            if ok:
                winners[path[:4]] += 1
            elif step == 6:
                missed = min(missed, angle)
        check(passed == int(ok), ('goal', path))
        winning = [j for j in offer if walk((*path, j))]
        check(clue == (winning[0] if step >= 3 and winning else 24), ('clue', path))
        if step >= 3:
            check(len(winning) <= 1, ('ambiguous', path))
        hints += int(clue != 24)
        return ok or bool(winning)

    for i in range(24):
        check(walk((i,)), ('unreachable', i))
    check(len(winners) == 576 and set(winners.values()) == {1}, 'every outbound triangle')
    check(next(rows, None) is None, 'trailing record')
    return dict(ports=24, invitations=len(winners), prefixes=sum(seen.values()),
                journeys=seen[6], correct=sum(winners.values()), clues=hints,
                nearestMiss=round(missed, 9), maxErrorBound=math.ceil(err*1e15)/1e15)


if __name__ == '__main__':
    print(json.dumps(verify(sys.stdin), sort_keys=True))
