"""Reconstruct the focus dial from orbital positions, in a second implementation.

cargo run --locked -q -p inf-game --example parallax | python3 benchmarks/parallax.py
"""
import json
import math
import sys
from decimal import Decimal, localcontext

ARC = 180 * 3600 / math.pi
UNITS = 9.46073e15 / 1.495978707e11
SITES = [
    ("奇恒", "霁舟", 1144, 1149),
    ("索娅", "砚洲", 1171, 1174),
    ("凯娅兰", "烬笙", 1133, 1144),
]


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b, strict=True))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def unit(a):
    m = math.hypot(*a)
    return tuple(x / m for x in a)


def angle(a, b):
    # Independent half-angle identity using the length of the chord.
    return 2 * ARC * math.asin(math.dist(unit(a), unit(b)) * .5)


def plus(a, b, t):
    return tuple(x + y * t for x, y in zip(a, b, strict=True))


def altitude(eye, up, at):
    return math.degrees(math.asin(dot(up, unit(sub(at, eye)))))


def fit(a, b, u, v):
    # Solve the 2 by 2 least squares system at extended precision.
    # A standard double dot product loses significant digits here.
    with localcontext() as c:
        c.prec = 55
        origin, other, x, y = [tuple(Decimal(str(t)) for t in p) for p in (a, b, u, v)]
        delta = sub(other, origin)
        uu, vv, uv = dot(x, x), dot(y, y), dot(x, y)
        denominator = uu * vv - uv * uv
        t = (vv * dot(x, delta) - uv * dot(y, delta)) / denominator
        s = (uv * dot(x, delta) - uu * dot(y, delta)) / denominator
        assert t > 0 and s > 0
        start = plus(origin, x, t)
        end = plus(other, y, s)
        assert math.dist(start, end) < 2e-8
        return math.hypot(*start) / UNITS


def remeasure(sample):
    rows = iter(sample)
    result = dict(accepted=0, pairs=0, settings=0, clear=0, cities=[])
    for index, (name, target, start, stop) in enumerate(SITES):
        tag, ordinal, city, star, a, b, *data = next(rows).split()
        assert [tag, int(ordinal), city, star, int(a), int(b)] == ["SITE", index, name, target, start, stop]
        assert len(data) == 7
        position = tuple(map(float, data[:3]))
        radius = float(data[3])
        assert 0 < radius < .01 and abs(math.hypot(*map(float, data[4:])) - 1) < 1e-12
        distance = math.hypot(*position) / UNITS
        nights = {}
        for era, decade in enumerate([start, stop]):
            for i in range(12):
                tag, e, day, *data = next(rows).split()
                assert [tag, int(e), int(day)] == ["N", era, i] and len(data) in (19, 22)
                values = list(map(float, data))
                assert all(map(math.isfinite, values))
                date, sun, alt, visible = values[:4]
                centre, eye, up, ray, *suns = [values[j:j + 3] for j in range(4, len(values), 3)]
                assert int(date / 10) == decade and abs(date - (decade + (i + .5) / 12) * 10) < .02
                assert abs(math.hypot(*up) - 1) < 1e-12
                assert math.dist(plus(centre, up, radius), eye) < 1e-12
                assert math.dist(unit(sub(position, eye)), ray) < 1e-13
                assert abs(altitude(eye, up, position) - alt) < 1e-9
                assert abs(max(altitude(eye, up, v) for v in suns) - sun) < 1e-9
                clear = alt >= 8 and sun <= -8
                assert visible == int(clear)
                result["clear"] += int(clear)
                nights[era, i] = (eye, ray, clear)
        active = best = 0
        shot = []
        for i in range(12):
            a, u, lit = nights[0, i]
            options = 0
            for j in range(12):
                b, v, other = nights[1, j]
                kind, first, second, *numbers = next(rows).split()
                assert (int(first), int(second)) == (i, j)
                result["pairs"] += 1
                shift = angle(u, v)
                if not (lit and other and shift >= 1):
                    assert kind == "X" and not numbers
                    continue
                assert kind == "P" and len(numbers) == 234
                assert abs(float(numbers[0]) - shift) < 1e-8
                assert abs(float(numbers[1]) - distance) < 1e-7
                assert abs(fit(a, b, u, v) - distance) < 1e-7
                options += 1
                result["accepted"] += 1
                if shift > best:
                    best, shot = shift, [i + 1, j + 1]
                valid = []
                previous = math.inf
                for d, (done, movement) in enumerate(zip(numbers[2::2], numbers[3::2], strict=True), 5):
                    result["settings"] += 1
                    expected = abs(10 * distance - d) <= .5
                    assert int(done) == int(expected)
                    if expected:
                        valid.append(d)
                    # Find where the sphere meets the first ray by bisection.
                    lo, hi = 0., d / 10 * UNITS + math.hypot(*a)
                    for _ in range(51):
                        m = (lo + hi) / 2
                        if math.hypot(*plus(a, u, m)) < d / 10 * UNITS:
                            lo = m
                        else:
                            hi = m
                    predicted = angle(u, sub(plus(a, u, lo), b))
                    assert abs(predicted - float(movement)) < 1e-8 and predicted < previous
                    previous = predicted
                assert len(valid) == 1
            active += int(options >= 2)
        assert active >= 3 and best >= 1
        result["cities"].append(dict(city=city, star=star, bestPair=shot, arcsec=round(best, 6), ly=round(distance, 6)))
    assert next(rows, None) is None
    return result


if __name__ == "__main__":
    print(json.dumps(remeasure(sys.stdin), sort_keys=True, ensure_ascii=False, indent=2))
