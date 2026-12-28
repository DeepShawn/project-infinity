"""Exact projective geometry and pixel inequalities for the seventh star.

Run cargo run --locked -p inf-game --example meridian | python3 benchmarks/dither.py
The reference never uses floating point, trig, peak order or the Rust matcher.
"""
from collections import Counter
from fractions import Fraction
from itertools import combinations, product
import json
import sys

# Rational unit vector (a / h, b / h) on the baseline circle.
eyes = [(169 - t*t, 26*t, 169 + t*t) for t in range(-12, 13)]
assert all(a*a + b*b == h*h for a, b, h in eyes)
phase = (-3, -1, 1, 3)  # Times 1/8 pixel.
sweep = [(0,), (0, 1), (0, 1, 2), (0, 1, 2, 3)]


def cell(x, den, shift):
    """Lower bound, in eighths of a pixel, for a true coordinate x/den."""
    return 8 * ((8*x + (shift+4)*den) // (8*den)) - 4 - shift


def worst(axis):
    # Boundaries are eighth-integers. All intervals are left-closed.
    return max(
        min(edges) + 8 - max(edges)
        for i in range(8)
        for edges in [[cell(i, 8, phase[j]) for j in axis]]
    )


def vector(eye, d):
    # Multiply positions of all foreground lights by focal length / 4.
    a, b, h = eyes[eye]
    return a*(256-d), b*(256-d), h


def accept(frames, eye, scale):
    """Orthogonal distance to the nearest integer trial, in image coordinates."""
    x, y, z = eyes[eye]
    h = z*scale
    bits = 0
    for a, b in frames:
        trial = (-(a*x + b*y)*2 + h) // (h*2)
        if not 16 <= trial <= 100:
            continue
        dx, dy = a*z + x*trial*scale, b*z + y*trial*scale
        if 2500*(dx*dx + dy*dy) < 81*h*h:
            bits |= 1 << (trial-16)
    return bits


def quantise(t, h):
    # Four co-registered observations. Each intersection is a continuous
    # interval. Twice its midpoint can always be encoded as a sixteenth.
    edges = [cell(t, h, p) for p in phase]
    for k in sweep:
        lo, hi = max(edges[i] for i in k), min(edges[i] for i in k) + 8
        assert lo*h <= 8*t < hi*h and (hi-lo) % 2 == 0
        yield (lo + hi) // 2
    assert hi-lo == 2
    for q in (1, 2, 4):
        u = (2*abs(t)*q+h) // (h*2)
        yield (8//q) * (-u if t < 0 else u)


def main(stream):
    plans = Counter()
    good = []
    for positions in combinations(range(16), 4):
        width = worst([p % 4 for p in positions])
        height = worst([p // 4 for p in positions])
        plans[width, height] += 1
        # 9/50 pixels must cover even a corner of the largest cell.
        if 2500*(width*width + height*height) < 81*16**2:
            good.append(sum(1 << p for p in positions))
    assert len(good) == 24 and sum(plans.values()) == 1820
    assert sorted(good) == [int(x, 16) for x in next(stream).split()]

    count = pairs = 0
    changes = [0]*7
    spread, peak = Fraction(9999), Fraction(0)
    for seed in range(156):
        a, c = 1+seed//13, seed % 13
        d = [22 + 6*((a*i+c) % 13) for i in range(13)]
        emit = [(0, q) for q in d[1:7]]
        for site, clock in product(range(6), range(4)):
            eye = 1 + site*4 + clock
            emit.extend([(eye, d[1+site]), (eye, d[7+(site+clock) % 6])])
        foreground = [vector(i, q) for i, q in emit]
        masks = []
        for j, (x, y, z) in enumerate(eyes):
            row = next(stream).split()
            assert len(row) == 120 and list(map(int, row[:2])) == [seed, j]
            exact = int(row[2], 16)
            observed = [int(t, 16) for t in row[3:10]]
            pts = list(map(int, row[10:]))
            axis = {d[0]} | {q for i, q in emit if i == j}
            assert exact == sum(1 << (q-16) for q in axis)
            scene = foreground + [vector(j, d[0])]
            frames = [[] for _ in changes]
            for u, v, w in scene:
                xx, yy, h = u*z-x*w*256, v*z-y*w*256, w*z
                samples = zip(quantise(xx, h), quantise(yy, h), strict=True)
                for points, pair in zip(frames, samples, strict=True):
                    points.append(pair)
                r, s = frames[3][-1]
                dist = (xx*8-r*h)**2 + (yy*8-s*h)**2
                assert dist <= 2*h*h
                if peak.numerator*(8*h)**2 < dist*peak.denominator:
                    peak = Fraction(dist, (8*h)**2)
            assert sorted(frames[3]) == list(zip(pts[::2], pts[1::2], strict=True))
            count += len(pts)//2
            # Check minimum separation before making any assumption about
            # unique matching of unordered observations in different frames.
            for (u, v, h), (r, s, k) in combinations(scene, 2):
                dist = (u*k-r*h)**2 + (v*k-s*h)**2
                if dist*spread.denominator < spread.numerator*(h*k)**2:
                    spread = Fraction(dist, (h*k)**2)
            for i, points in enumerate(frames):
                measured = accept(points, j, 8)
                assert measured == observed[i], (seed, j, i)
                changes[i] += (exact ^ measured).bit_count()
            assert observed[3] == exact
            masks.append(exact)
        for i, j in combinations(range(1, 25), 2):
            if (i-1)//4 != (j-1)//4:
                assert (masks[0] & masks[i] & masks[j]) == 1 << (d[0]-16)
                pairs += 1
    assert next(stream, None) is None and spread == 36 and pairs == 37440
    assert count == 214500 and changes == [11064, 8088, 3972, 0, 10920, 7104, 0]
    print(json.dumps(dict(
        pairs=pairs, rays=count, images=156*25, minSeparationSquared=str(spread),
        maxErrorSquared=str(peak), hypotheses=156*25*85,
        plans=sum(plans.values()), guaranteed=len(good), reconstructions=156*25*len(good),
        quantisedChanges=changes[4:], combinedChanges=changes[:4],
        worstAxes={str(k): n for k, n in sorted(plans.items())}
    ), indent=2))


if __name__ == "__main__":
    main(sys.stdin)
