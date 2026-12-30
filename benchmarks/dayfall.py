"""Independent topocentric audit, fed body-fixed centres (AU) and real eyes (m).

Use chord angles and integrate the smaller vertical semi-width with
composite Simpson quadrature. No area formula from the game is used.
"""

from math import asin, cos, dist, fsum, isfinite, pi, sin, sqrt
import json
import sys

AU = 149_597_870_700


def norm(p):
    return dist(p, (0, 0, 0))


def unit(p):
    n = norm(p)
    return tuple(v/n for v in p)


def dot(a, b):
    return fsum(x*y for x, y in zip(a, b))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def covered(d, r, steps=256):
    if d >= 1+r:
        return 0.
    if d <= abs(1-r):
        return min(1., r**2)
    # The disks intersect on a vertical line. Substitute x=centre+R*sin(a)
    # separately for each interval, to smooth the endpoints of both circles.
    j = (1+d*d-r*r)/(2*d)

    def columns(radius, start, stop):
        left, right = (asin(max(-1., min(1., x/radius))) for x in (start, stop))
        h = (right-left)/steps
        return 2*radius**2*h/3*fsum(
            (1 if k in (0, steps) else 4 if k % 2 else 2)*cos(left+h*k)**2
            for k in range(steps+1)
        )
    return (columns(1., j, 1.)+columns(r, -r, j-d))/pi


def observe(eye, sun, moon, sr, mr):
    def apparent(world, size):
        v = tuple(c-p/AU for c, p in zip(world, eye))
        return unit(v), asin(size/norm(v))
    a, s = apparent(sun, sr)
    b, m = apparent(moon, mr)
    d = 2*asin(dist(a, b)/2)/s
    z = unit(eye)
    y = unit(tuple(p-q*dot(a, z) for p, q in zip(z, a)))
    x = cross(a, y)
    u, v = dot(x, b), dot(y, b)
    k = d/sqrt(u*u+v*v)
    return 2*sin(s/2), 2*sin(m/2), u*k, v*k, covered(d, m/s), asin(dot(z, a))


def audit(rows):
    lines = iter(rows)
    def fields(tag, count):
        values = next(lines, '').split()
        if len(values) != count+len(tag) or values[:len(tag)] != tag:
            raise ValueError('missing or misplaced '+str(tag))
        numbers = list(map(float, values[len(tag):]))
        if not all(map(isfinite, numbers)):
            raise ValueError('nonfinite')
        return numbers

    sr, mr, radius = fields(['S'], 3)
    names = ['科贡斯', '娜玛港', '苏玛']
    eyes = [fields(['P', str(i), city], 3) for i, city in enumerate(names)]
    if not all(abs(norm(p)-radius) < 100000 for p in eyes):
        raise ValueError('unexpected height')
    maximum = [0.]*6
    curves = [[] for _ in names]
    for second in range(721):
        row = fields(['T', str(second)], 6)
        for i, p in enumerate(eyes):
            got = fields(['E', str(i)], 6)
            expected = observe(p, row[:3], row[3:], sr, mr)
            for j, (actual, want) in enumerate(zip(got, expected)):
                maximum[j] = max(maximum[j], abs(actual-want))
            curves[i].append(expected[4])
    if next(lines, None) is not None:
        raise ValueError('excess observations')
    limits = [1e-13, 1e-13, 1e-9, 1e-9, 1e-8, 1e-12]
    if any(m > lim for m, lim in zip(maximum, limits)):
        raise ValueError(maximum)
    result = []
    for name, series in zip(names, curves):
        partial = [t for t, a in enumerate(series) if 0 < a < 1]
        half = [t for t, a in enumerate(series) if abs(a-.5) <= .015]
        result.append(dict(city=name, partial=[min(partial), max(partial)],
                           total=series.count(1.), peak=round(max(series), 7),
                           half=half, covered=[round(series[t], 7) for t in half]))
    return dict(samples=2163, steps=256, maximum_errors=maximum, cities=result)


if __name__ == '__main__':
    print(json.dumps(audit(sys.stdin), ensure_ascii=False, indent=2))
