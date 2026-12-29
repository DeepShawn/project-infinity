"""Independent half-angle root isolation for the delayed gate experiment.

cargo run --locked -q -p inf-physics --example returning | python3 benchmarks/returning.py
No table is read by the game. Distances are in the table's own units.
"""
import csv
import json
import math
import sys
from collections import Counter


def roots(a):
    """List all real roots in [-1,1], coefficients in ascending powers."""
    a = list(a)
    while a and a[-1] == 0:
        a.pop()
    if not a:
        raise ValueError("zero polynomial")
    if len(a) == 1:
        return []
    if len(a) == 2:
        root = -a[0] / a[1]
        return [root] if abs(root) <= 1 else []
    stops = [-1.0, *roots([i * v for i, v in enumerate(a) if i]), 1.0]

    def value(x):
        return math.fsum(c * x**i for i, c in enumerate(a))

    result = {x for x in stops if abs(value(x)) <= 2e-13}
    for p, q in zip(stops, stops[1:]):
        fp = value(p)
        if fp * value(q) >= 0:
            continue
        for _ in range(60):
            x = (p + q) / 2
            fx = value(x)
            if fx == 0:
                p = q = x
                break
            if fp * fx > 0:
                p = x
            else:
                q = x
        result.add((p + q) / 2)
    return sorted(result)


def dot(x, y):
    return (x.conjugate() * y).real


def expected(h, delay):
    def path(kind, pos, v, exit_time=0, impact=0, entry=0, s=0):
        # The last ray has unit speed even after a collision.
        assert abs(abs(v) - 1) < 2e-12
        assert abs(pos) <= 15
        if v.real > 0:
            z = pos.imag + v.imag * (6 - pos.real) / v.real
            assert abs(z - h - 1.25) > 3.75
        along = dot(pos, v)
        dt = math.sqrt(along**2 + 225 - abs(pos)**2) - along
        last = pos + v * dt
        angle = math.degrees(math.atan2(last.imag, last.real))
        stop = (impact or exit_time) + dt
        return (kind, s, exit_time, impact, entry, stop, angle,
                pos.real, pos.imag, v.real, v.imag, last.real, last.imag)

    if abs(h + 1.25) > 3.75:
        yield path("M", -15, 1)
    elif abs(h) >= 0.75:
        yield path("D", 4 + 2j * h, -1, 21 - delay, 0, 21)

    # Half-angle substitution also represents a grazing contact at either
    # end. It carries no impulse, so only count the direct passage above.
    d = 1.5
    for u in roots([h, d - delay, 2 * h, d + delay, h]):
        if abs(u) >= 1 - 1e-12 or abs(u) < 1e-12:
            continue
        s, c = 2 * u / (1 + u*u), (1 - u*u) / (1 + u*u)
        normal = complex(-c, s)
        # Project the velocity onto the contact tangent, then work
        # backwards from both mouths until separation is one diameter.
        v = 1 - dot(1, normal) * normal
        gap = (delay + (2 - d * normal.real) / v.real) / 2
        before = delay - gap
        z = gap * v.imag
        if min(gap, before) <= 0 or abs(z - h - 1.25) > 3.75:
            continue
        young = (6 + z * 1j) - gap * v
        old = (4 + (2 * h - z) * 1j) - before * v
        assert abs(young - old - d * normal) < 3e-11
        assert abs(young.imag) < 1e-12
        impact = 15 + young.real
        assert impact > before
        impulse = dot(1 + v, normal) * normal
        assert abs(1 - impulse - v) < 1e-12
        yield path("+" if s > 0 else "-", old, -v + impulse, impact - before,
                   impact, impact + gap, s)


HEADER = "level,ticks,rank,kind,s,exit,impact,entry,stop,angle,x,z,vx,vz,rim_x,rim_z".split(",")


def check(stream):
    """Require all rows in order. Every event and terminal vector is measured."""
    reader = csv.reader(stream)
    if next(reader, None) != HEADER:
        raise ValueError("returning: column order")
    groups = Counter()
    count = early = 0
    errors = dict.fromkeys(HEADER[4:], 0.0)
    for k in range(-42, 43):
        for t in range(32, 81):
            outcomes = list(expected(k / 8, t / 4))
            groups["".join(a[0] for a in outcomes)] += 1
            for rank, (kind, *values) in enumerate(outcomes):
                row = next(reader, [])
                if len(row) != len(HEADER) or row[:4] != [str(k), str(t), str(rank), kind]:
                    raise ValueError(f"returning: wrong history at {k}, {t}, {rank}")
                for field, observed, reference in zip(HEADER[4:], row[4:], values, strict=True):
                    error = abs(float(observed) - reference)
                    if not error < 3e-9:
                        raise ValueError(f"returning: {k}, {t}, {rank}, {field}: {observed} vs {reference}")
                    errors[field] = max(errors[field], error)
                early += values[4] < values[3]
                count += 1
    if next(reader, None) is not None:
        raise ValueError("returning: extra rows")
    triples = sum(v for k, v in groups.items() if len(k) == 3)
    if (sum(groups.values()), count, early, triples) != (4165, 6667, 776, 175) or "" in groups:
        raise ValueError("returning: incomplete grid")
    return dict(settings=sum(groups.values()), histories=count, beforeEntry=early,
                three=triples, groups=groups, max_error=errors)


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin), sort_keys=True, allow_nan=False))
