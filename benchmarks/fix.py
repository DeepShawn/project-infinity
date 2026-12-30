"""Solve the four clock records independently, with pivoted row reduction.

cargo run -q -p inf-game --example fix | python3 benchmarks/fix.py
"""
from decimal import Decimal as D, ROUND_HALF_UP, localcontext
from itertools import permutations
import json
import sys


def diff(a, b):
    return tuple(x - y for x, y in zip(a, b, strict=True))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def length(a):
    return dot(a, a).sqrt()


def invert(clocks):
    """Solve in the absolute frame, pivoting x, y and z. No town input."""
    *ref, first = clocks[0]
    sub = dot(ref, ref) - first**2
    rows = []
    for *point, t in clocks[1:]:
        rows.append([*diff(point, ref), first - t, (dot(point, point) - t*t - sub) / 2])
    for i in range(3):
        k = max(range(i, 3), key=lambda j: abs(rows[j][i]))
        rows[i], rows[k] = rows[k], rows[i]
        pivot = rows[i][i]
        assert abs(pivot) > D("1e-10")
        rows[i] = [x/pivot for x in rows[i]]
        for j in range(3):
            if i != j:
                rows[j] = diff(rows[j], [rows[j][i]*x for x in rows[i]])
    v = [-row[3] for row in rows]
    p = [row[4] for row in rows]
    a = dot(v, v) - 1
    b = dot(v, diff(p, ref)) + first
    c = dot(diff(p, ref), diff(p, ref)) - first**2
    delta = (b*b-a*c).sqrt()
    for t in sorted([(-b-delta)/a, (-b+delta)/a]):
        at = tuple(x+t*y for x, y in zip(p, v, strict=True))
        for *point, clock in clocks:
            # Check the original unsquared equation, including flight direction.
            assert abs(t+length(diff(at, point))-clock) < D("1e-41")
        yield (*at, t)


def verify(rows):
    records = iter(rows)

    def get(letter, n):
        key, *fields = next(records).split()
        assert key == letter and len(fields) == n
        return fields

    def vector(key, n):
        return tuple(map(D, get(key, n)))

    codes = set()
    count = blind = distinct = 0
    horizon = 1
    margin = D("1")
    story = []
    for site in range(3):
        index, radius, name, other = get("S", 4)
        assert int(index) == site
        scale = D(radius)*1000 / D(299792458)
        towns = [vector("P", 3) for _ in range(2)]
        assert all(abs(length(dir_) - 1) < D("1e-12") for dir_ in towns)
        for array in range(6):
            for who in [0, 1]:
                bank, sender, code = get("C", 3)
                assert int(bank) == array and int(sender) == who and code not in codes
                codes.add(code)
                ticks = [vector("E", 4) for _ in range(4)]
                game = [vector("E", 4) for _ in range(2)]
                if not who:
                    reference = ticks
                for r, u in zip(reference, ticks, strict=True):
                    assert length(diff(r, u)) < D("1e-12")
                for perm in permutations(ticks):
                    events = list(invert(perm))
                    assert events[0][-1] < events[1][-1]
                    for j, event in enumerate(events):
                        assert length(diff(event, game[j])) < D("1e-9")
                        assert length(diff(event[:3], towns[j])) < D("1e-9")
                    count += 1
                clocks = [e[:3] for e in ticks]
                example = []
                for k in range(5):
                    *point, tick, u, v, mask = vector("R", 7)
                    clocks.append(point)
                    raw = [(t+length(diff(pos, point)))*scale*10 for *pos, t in events]
                    for val in raw:
                        margin = min(margin, abs(val % 1 - D("0.5")))
                    values = [s.to_integral_value(rounding=ROUND_HALF_UP) for s in raw]
                    assert [u, v] == values and tick == values[who]
                    assert mask == sum(1 << i for i, val in enumerate(values) if val == tick)
                    if k == 2:
                        assert u == v and mask == 3
                        blind += 1
                    else:
                        assert u != v and mask == 1 << who
                        distinct += 1
                    example.append(int(tick))
                for clock in clocks:
                    for town in towns:
                        ray = diff(clock, town)
                        horizon = min(horizon, dot(ray, town)/length(ray))
                if array == site and who == [1, 0, 1][site]:
                    story.append(dict(cities=[name, other], arrivals_dms=example,
                                      origins_ns=[round(e[-1]*scale*10**6) for e in events]))
    assert next(records, None) is None
    assert margin > D("1e-8") and horizon > 0
    assert count == 864 and len(codes) == 36 and (blind, distinct) == (36, 144)
    return dict(precision=52, calls=len(codes), inversions=count, ambiguous=blind,
                distinguishable=distinct, min_elevation_sine=float(round(horizon, 6)),
                min_rounding_margin_ns=int(margin*100000), story=story)


if __name__ == "__main__":
    with localcontext() as context:
        context.prec = 52
        print(json.dumps(verify(sys.stdin), ensure_ascii=False, indent=2))
