"""Check every integer exposure with an independent fourth-order Runge–Kutta solve.

XZ and YW are pairs of real coordinates stored in two complex numbers. Only
addition and real scaling are used for displacements. There is no complex force.
"""
from collections import Counter
from itertools import combinations, product
from math import floor, pi
import json
import sys

PAIRS = tuple(combinations(range(4), 2))
G = 4 * pi ** 2
PIXELS = 512
DAYS = 60


def model(stage, x, z, m, side, sensor, subdivisions=1):
    offset = 0.8 * side * (1j if stage == 2 else 1)
    q = [-2.2-1.15j, 2.05-1.12j, 0.17+2.21j, .2*complex(x, z),
         0j, 0j, 0j, offset,
         3.4-5.3j, 3+5j, -6.2-0.5j, 0j,
         0j, 0j, 0j, 0j]
    masses = (.18, .25, .12, 1 + .5*m)
    h = 1 / (365.25 * subdivisions)

    def derivative(p):
        a = [0j]*8
        for i, j in PAIRS:
            u, v = p[j] - p[i], p[j+4] - p[i+4]
            r2 = abs(u)**2 + abs(v)**2 + 0.012**2
            k = G / (r2**2 if stage == 2 else r2**1.5)
            u *= k
            v *= k
            a[i] += u*masses[j]
            a[j] -= u*masses[i]
            a[i+4] += v*masses[j]
            a[j+4] -= v*masses[i]
        return p[8:] + a

    data = []
    for day in range(DAYS):
        if day == 16 and sensor >= 2:
            q[12 + (sensor-2) % 3] += 5.2j if sensor >= 5 else 5.2
        for _ in range(subdivisions):
            a = derivative(q)
            b = derivative([p+h*v/2 for p, v in zip(q, a)])
            c = derivative([p+h*v/2 for p, v in zip(q, b)])
            d = derivative([p+h*v for p, v in zip(q, c)])
            q = [p+h*(u+2*v+2*w+t)/6 for p, u, v, w, t in zip(q, a, b, c, d)]
        if day % 10 == 9:
            for i in range(3):
                data.extend([q[i].real * PIXELS, q[i].imag * PIXELS])
                if sensor == 1:
                    data.append(-q[12+i].real*10000/632.41077)
    return data


def expected():
    for stage in range(3):
        masses = range(5) if stage else [2]
        signs = [-1, 1] if stage else [0]
        instruments = ([0], [0, 1], [0, 2, 3, 4, 5, 6, 7])[stage]
        yield from product([stage], range(-4,5), range(-4,5), masses, signs, instruments)


def require(value, key):
    if not value:
        raise ValueError(str(key))


def digitize(values):
    return tuple(floor(v+0.5) if v >= 0 else -floor(0.5-v) for v in values)


def tables(lines):
    rows = {}
    for row in lines:
        fields = tuple(map(int, row.split()))
        key = fields[:6]
        require(len(key) == 6 and key not in rows and len(fields) == (60 if key[-1] == 1 else 42), key)
        rows[key] = fields[6:]
    keys = set(expected())
    require(set(rows) == keys, ("keys", len(keys ^ set(rows))))
    return rows


def verify(rows):
    weak = []
    for key, photo in rows.items():
        raw = model(*key)
        if digitize(raw) != photo or any(abs(abs(x-round(x))-.5) < 1e-4 for x in raw):
            # Refine readings next to a half-pixel boundary and require that
            # the two independent smaller steps agree after rounding.
            half = model(*key, subdivisions=2)
            quarter = model(*key, subdivisions=4)
            require(digitize(half) == digitize(quarter) == photo, ("measurement", key))
            weak.append(key)
    return weak


def identify(rows):
    def groups(stage, optic):
        return Counter(row for k, row in rows.items() if k[0] == stage and k[-1] == optic)

    summaries = []
    for i, optic in [(0,0), (1,0), (1,1), (2,0), (2,2), (2,3), (2,4)]:
        counts = groups(i, optic)
        pairs = i == 2 or (i == 1 and optic == 0)
        require(set(counts.values()) == {2 if pairs else 1}, (i, optic))
        summaries.append([i, optic, len(counts), sum(counts.values())])
    choices = [0]*4
    per_star = [0]*3
    closest = 0
    sep = []
    for x, z, m in product(range(-4,5), range(-4,5), range(5)):
        def delta(stage, sensor):
            a, b = (rows[stage,x,z,m,sign,sensor] for sign in (-1,1))
            return max(abs(l-r) for l, r in zip(a, b, strict=True))
        require(delta(1,0) == 0 and delta(1,1) >= 2, ("spectrum",x,z,m))
        for j in [0,2,3,4]:
            require(delta(2,j) == 0, ("reflection",x,z,m,j))
        gaps = [delta(2,j) for j in [5,6,7]]
        options = [value >= 2 for value in gaps]
        choices[sum(options)] += 1
        per_star = [p+q for p,q in zip(per_star, options)]
        starts = [-2.2-1.15j, 2.05-1.12j, 0.17+2.21j]
        near = min(range(3), key=lambda i: abs(starts[i]-.2*complex(x,z)))
        closest += options[near]
        sep.append(max(gaps))
    require(choices[0] == 0, "unresolvable plate")
    return dict(exposures=len(rows), measurements=sum(len(v) for v in rows.values()),
                groups=summaries, choices=choices, stars=per_star, closest=closest,
                minGap=min(sep), maxGap=max(sep))


if __name__ == "__main__":
    plates = tables(sys.stdin)
    result = identify(plates)
    result["refinements"] = verify(plates)
    print(json.dumps(result, indent=2))
