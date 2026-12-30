"""Independently audit an expanding spherical aperture on real web samples.

The game brackets events by integral bisection. This reader uses continuous
line/sphere intersections and verifies selection on a complete extra sample.
"""
import json
import sys
from collections import Counter
from math import ceil, dist, isfinite, sqrt

SEEDS = (7, 1, 42, 771, 119, 13, 26, 89, 55, 307, 1081, 40918)
QUALITIES = ((32, 24000), (64, 60000), (64, 110000), (64, 220000))
APERTURES = (0.08, 0.11, 0.15, 0.2, 0.27, 0.36, 0.48, 0.64, 0.1, 0.125, 0.18, 0.23, 0.31, 0.41, 0.55, 0.72, 0.8, 0.9, 1.0, 1.15)


def crossing(p, grain, r, direction):
    """Continuous inward or outward crossing, independent of sampling rate."""
    start, v = grain[:3], grain[3:]
    first = dist(start, p)
    last = dist([a+b for a, b in zip(start, v)], p)
    if not (first < r < last if direction else last < r < first):
        raise ValueError('invalid endpoints')
    dx = tuple(a-b for a, b in zip(start, p))
    a = sum(z*z for z in v)
    b = sum(z*t for z, t in zip(v, dx))
    c = sum(z*z for z in dx)-r*r
    h = sqrt(b*b-a*c)
    if direction:
        return (-b+h)/a if b < 0 else -c/(b+h)
    return c/(-b+h)


def step(t):
    x = t * 1000
    return round(x) if abs(x-round(x)) < 1e-10 else ceil(x)


def select(p, sample):
    items = [(dist((x+vx, y+vy, z+vz), p), dist((x, y, z), p), i)
             for i, (x, y, z, vx, vy, vz) in enumerate(sample)]
    for r in APERTURES:
        lanes = []
        spans = []
        for direction in (0, 1):
            pool = sorted((g[direction], g[2]) for g in items
                          if g[direction] < r < g[1-direction])
            if len(pool) < 12:
                break
            times = sorted((step(crossing(p, sample[i], r, direction)), i)
                           for _, i in pool[:24])
            if times[-6][0]-times[5][0] < 8:
                break
            spans.append(set(range(times[5][0], times[-6][0])))
            lanes.append([sample[i] for _, i in times[:6]+times[-6:]])
        if len(lanes) == 2:
            x, y = spans
            if len(x & y) >= 8 or len(set(range(min(x | y), max(x | y)+1)) - (x | y)) >= 8:
                return r, lanes
    raise ValueError('no feasible selection')


def verify(p, r, s, ticks, edges, direction):
    if r not in APERTURES or len(s) != 12 or len(set(s)) != 12:
        raise ValueError('no such aperture or repeated grain')
    times = [crossing(p, g, r, direction) for g in s]
    found = [step(t) for t in times]
    if found != sorted(found) or found != ticks:
        raise ValueError('intersection steps')
    a, b = ticks[5], ticks[6]-1
    if not 1 <= a <= b < 1000 or b-a+1 < 8:
        raise ValueError('unusable interval')
    c = [sum(t <= i for t in ticks) for i in (a-1, a, b, b+1)]
    if edges != [a, b]+c:
        raise ValueError('replay')
    return a, b


def audit(rows):
    it = iter(rows)

    def get(tag, length, kind):
        parts = next(it, '').split()
        if len(parts) != length+1 or parts[0] != tag:
            raise ValueError(('bad row', tag, parts))
        fields = tuple(map(kind, parts[1:]))
        if not all(map(isfinite, fields)):
            raise ValueError('invalid number')
        return fields

    total = 0
    selected = 0
    radii = Counter()
    widths = []
    profiles = []
    example = None
    together = 0
    for grid, count in QUALITIES:
        intervals = []
        overlap = 0
        for seed in SEEDS:
            a, b, c, n, k, points = get('W', 6, int)
            stride = ceil(n/44000)*2
            if (a, b, c) != (seed, grid, count) or not 0 < k < 4096 or not 0 < points == ceil(n/stride) <= 22000:
                raise ValueError('web')
            full = seed == 7 and grid == 32
            sample = [get('P', 6, float) for _ in range(points)] if full else []
            for j in range(k):
                index, x, y, z, r = get('K', 5, float)
                if j != index:
                    raise ValueError('knot')
                p = (x, y, z)
                lanes, spans = [], []
                for direction in (0, 1):
                    row = list(get('A', 18, int))
                    group = [get('T', 6, float) for _ in range(12)]
                    spans.append(verify(p, r, group, row[6:], row[:6], direction))
                    lanes.append(group)
                if full:
                    if select(p, sample) != (r, lanes):
                        raise ValueError('selection')
                    selected += 1
                (a, b), (c, d) = spans
                t, proof = get('E', 2, int)
                if max(a, c) <= min(b, d):
                    l, h = max(a, c), min(b, d)
                    overlap += 1
                    kind = 1
                else:
                    l, h = min(b, d)+1, max(a, c)-1
                    kind = 2
                if h-l < 7 or not l <= t <= h or proof != kind:
                    raise ValueError('wrong conclusion')
                if example is None:
                    example = dict(seed=seed, grid=grid, count=count, knot=j,
                                   radius=r, half=spans, proof=[l, h])
                radii[str(r)] += 1
                total += 1
                intervals.append(h-l+1)
        profiles.append(dict(particles=count, knots=len(intervals), together=overlap,
                             apart=len(intervals)-overlap, min=min(intervals), max=max(intervals)))
        together += overlap
        widths.extend(intervals)
    if next(it, None) is not None:
        raise ValueError('extra data')
    return dict(worlds=len(SEEDS)*len(QUALITIES), knots=total, crossings=24*total,
                checks=8*total, full_selections=selected, profiles=profiles,
                together=together, apart=total-together, aperture=dict(sorted(radii.items())),
                median=sorted(widths)[total//2], example=example)


if __name__ == '__main__':
    print(json.dumps(audit(sys.stdin), ensure_ascii=False, indent=2))
