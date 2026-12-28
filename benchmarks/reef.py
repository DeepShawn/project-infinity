#!/usr/bin/env python3
"""A scalar reference for freehand charts, including global tower selection.

Populate the shore from rectangles, integrate a complete ocean separately
for each phase, then check every ordered pair without the Rust bit masks.
"""
import math
import statistics

from phase_sea import WIDTH, HEIGHT, point, measure


WALL = list(range(7, 160, 16))
CHARTS = {
    "empty": [],
    "breakwater": [23, 39, 55, 71],
    "sealed": WALL,
    "sluice": [tile for tile in WALL if tile != 87],
    "infinity": [36, 37, 41, 42, 51, 54, 56, 59, 66, 71, 76,
                 83, 86, 88, 91, 100, 101, 105, 106],
}


def observations(rocks):
    wet = set(range(WIDTH * HEIGHT))
    for tile in rocks:
        row, col = divmod(tile, 16)
        left = 1 + col * 3 if col > 0 else 0
        top = 2 + row * 3 if row > 0 else 0
        bottom = 5 + row * 3 if row < 9 else HEIGHT
        for y in range(top, bottom):
            for x in range(left, 4 + col * 3):
                wet.remove(point(x, y))
    edges = [(a, b) for a in sorted(wet) for b in (a + 1, a + WIDTH)
             if b in wet and b % WIDTH >= a % WIDTH]
    sites = [point(x, y) for y in range(3, 30) for x in range(25, 46)
             if all(point(i, j) in wet for i in range(x-1, x+2) for j in range(y-1, y+2))]
    raw = [measure(edges, sites, phase) for phase in range(24)]
    for site, powers in zip(sites, zip(*raw)):
        baseline = statistics.fmean(powers)
        if baseline >= 1e-6:
            yield site, [math.floor(100 * p / baseline + 0.5) for p in powers]


def select(sites):
    for a, dark in sites.items():
        for b, bright in sites.items():
            dist = (a // WIDTH - b // WIDTH)**2 + (a % WIDTH - b % WIDTH)**2
            if dist < 81:
                continue
            margins = [min(30 - lo, hi - 170) for lo, hi in zip(dark, bright)]
            good = [i for i, gap in enumerate(margins) if gap >= 0]
            gap = min(map(abs, margins))
            if len(good) == 1 and good[0] != 0 and gap >= 3:
                # Maximise worst-case margin, then distance, then prefer
                # the first pair in scan order, even if dict order changes.
                yield (gap, dist, -a, -b), (a, b, 15 * good[0], gap, dark, bright)


def sequence(values):
    return ' '.join(map(str, values)) or '-'


if __name__ == '__main__':
    print('chart,tiles,dark,bright,degrees,gap,dark_readings,bright_readings')
    for name, tiles in CHARTS.items():
        pair = max(select(dict(observations(tiles))), default=None)
        if pair:
            low, high, angle, margin, x, y = pair[1]
            print(name, sequence(tiles), low, high, angle, margin, sequence(x), sequence(y), sep=',')
        else:
            print(name, sequence(tiles), '-,-,-,-,-,-', sep=',')
