#!/usr/bin/env python3
"""An independent lift of the 24-cell's parallel transport.

The axes of the local left frame are moved as four-dimensional vectors.
Recover the quaternion by continuity from the matrix that turns all three
axes. The sign of the scalar part is *not* forced positive on a loop.
"""
from collections import Counter
from math import sqrt, dist
import json
import sys

if __package__:
    from .armillary import Reader, apply, check, dot, geometry, rotation
else:
    from armillary import Reader, apply, check, dot, geometry, rotation

I = (1., 0., 0., 0.)


def basis(p):
    r, i, j, k = p
    return [(-i, r, k, -j), (-j, -k, r, i), (-k, j, -i, r)]


def transform(p, q):
    """Rotated columns expressed in the frame at the destination."""
    arc = rotation(p, q)
    columns = [apply(arc, v) for v in basis(p)]
    return [tuple(dot(u, v) for v in columns) for u in basis(q)]


def compose(a, b):
    rows = list(zip(*b))
    return [tuple(dot(x, y) for y in rows) for x in a]


def lift(matrix, before):
    # Recover four times the outer product of the unit spinor with
    # itself. Its longest row gives either of the two possible signs.
    (a, b, c), (d, e, f), (g, h, i) = matrix
    squares = [
        (1+a+e+i, h-f, c-g, d-b),
        (h-f, 1+a-e-i, b+d, c+g),
        (c-g, b+d, 1-a+e-i, f+h),
        (d-b, c+g, f+h, 1-a-e+i),
    ]
    row = max(squares, key=lambda r: dot(r, r))
    factor = (1 if dot(row, before) > 0 else -1) / sqrt(dot(row, row))
    rotor = tuple(x*factor for x in row)
    check(abs(dot(before, rotor)-sqrt(3)/2) < 1e-12, "lift is not continuous")
    return rotor


def walk_six():
    points, roads = geometry()
    turn = {(a, b): transform(points[a], points[b]) for a in range(24) for b in roads[a]}

    def extend(last, route, axes, spin):
        if len(route) == 6:
            yield route, axes, spin
            return
        for via in roads[last]:
            if len(route) == 5 and via != 0:
                continue
            if len(route) == 4 and via not in roads[0]:
                continue
            next_axes = compose(turn[last, via], axes)
            yield from extend(via, route+(via,), next_axes, lift(next_axes, spin))

    return extend(0, (), [(1., 0., 0.), (0., 1., 0.), (0., 0., 1.)], I)


def address(route):
    code = 0
    for port in route:
        code = code*24 + port
    return code


def verify(stream):
    rows = Reader(stream)
    dark = []
    signs = Counter()
    count = [0, 0, 0, 0]
    frame_count = Counter()
    reference = (1, 2, 4, 16, 21, 0)
    tours = list(walk_six())
    fixed, = [v for route, _, v in tours if route == reference]
    for route, axes, rotor in tours:
        row = rows.pop("L", 12)
        code = address(route)
        check(int(row[0]) == code, "missing or reordered loop")
        received = tuple(map(int, row[1:5]))
        check(dist(rotor, [v/54 for v in received]) < 1e-12, "wrong sign or angle")
        signs[received] += 1
        north = dist(I[:3], [r[0] for r in axes]) < 1e-12
        if north:
            frame_count[received] += 1
        # The sign cannot be recovered from an ordinary arrow. Both signs rotate it
        # the same way. Read the relative fringe at phase 0 and pi/3.
        quiet = dist(rotor, (-1., 0., 0., 0.)) < 1e-12
        half = north and abs(rotor[0]) < 1e-12
        twin = dist(rotor, tuple(-x for x in fixed)) < 1e-12
        check(list(map(int, row[5:8])) == [quiet, half, twin], "wrong verdict")
        # Square the length of each sum/difference instead of taking the
        # dot product between the two incoming beams.
        def light(arm, cosine, sign):
            common = sum((x + sign * y * cosine)**2 for x, y in zip(arm, rotor))
            transverse = sum(y*y*(1-cosine*cosine) for y in rotor)
            return (common + transverse)/4
        ports = [light(arm, phase, sign) for arm, phase in [(I, 1.), (fixed, .5)] for sign in [1, -1]]
        check(dist(ports, list(map(float, row[8:]))) < 1e-12, "wrong output power")
        if quiet:
            dark.append(route)
        for i, hit in enumerate((quiet, half, twin)):
            count[i] += hit
    for first in dark:
        for second in dark:
            a, b, w, x, y, z, met = map(int, rows.pop("D", 7))
            check((a, b) == (address(first), address(second)), "missing double")
            check((w, x, y, z) == (1458, 0, 0, 0), "full rotation failed")
            good = set(first).intersection(second) == {0, 6}
            check(met == int(good), "wrong second plane")
            count[3] += good
    check(not rows.row, "excess rows")
    pairs = sum(tuple(-x for x in k) in signs for k in signs)//2
    return dict(closed=len(tours), lifts=len(signs), oppositePairs=pairs,
                pointingNorth=sum(frame_count.values()), northLifts=len(frame_count),
                doubles=len(dark)**2, hits=count, powerReadings=4*len(tours),
                maxErrorBelow1eMinus12=True)


if __name__ == "__main__":
    print(json.dumps(verify(sys.stdin), indent=2))
