#!/usr/bin/env python3
"""Reconstruct every change in length and mass solely from gate sizes.

Read stdout from the Rust foldway example. The two tracks are advanced
independently. A cargo crossing need not coincide with a human crossing.
"""
from fractions import Fraction as Q
from itertools import groupby
import json
import sys


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def run(header, lines):
    _, site, home, a, b, u, v, km, limit, blocks = header
    site, home, u, v, km, limit, blocks = map(int, (site, home, u, v, km, limit, blocks))
    require(site in range(3) and home in (0, 1) and a != b and min(u, v, km) > 0, "towns")
    require(limit == [18, 33, 67][site] and 80 < blocks < 200, "street")
    gates = []
    for line in lines[:4]:
        code, town, dest, x, y = line
        require(code == "G" and Q(x) > 0 and Q(y) > 0, "aperture")
        gates.append((int(town), int(dest), Q(x), Q(y)))
    require([g[:2] for g in gates] == [(0, 1), (1, 0), (1, 3), (0, 2)], "connection")
    factors = []
    for _, j, x, y in gates:
        rx, ry = gates[j][2] / x, gates[j][3] / y
        require(abs(rx - ry) < Q(1, 10**12), "non-uniform gate")
        factors.append(rx)
    cycle = factors[0] * factors[2]
    require(cycle == Q(5, 4) and factors[1] * factors[3] * cycle == 1, "round trip")

    # Only a transition from street 0 to 1 can increase scale on this
    # path. Do not infer the position of the seal from the player.
    sizes = [Q(1), Q(1)]
    rooms, timings = [0, 0], [[], []]
    gap = 0
    held = done = 0
    pick = drop = locked = None
    for i, row in enumerate(lines[4:]):
        tag, tick, who, length, seal, mass, grip, latch, won = row
        require(tag == "T" and int(tick) == i and not done, "missing or extra tick")
        who, seal, grip, latch, won = map(int, (who, seal, grip, latch, won))
        require(all(x in (0, 1) for x in (who, seal, grip, latch, won)), "invalid state")
        if grip != held:
            if grip == 1:
                require(pick is None and who == seal == 0, "pick")
                pick = i
            else:
                require(drop is None and who == seal == 1, "drop")
                drop = i
            held = grip
        for k, town in enumerate((who, seal)):
            if rooms[k] != town:
                require(grip and i > 0, "unattended crossing")
                sizes[k] *= factors[2 * rooms[k]]
                rooms[k] = town
                timings[k].append(i)
        gap += who != seal
        require(abs(Q(length) - sizes[0]) < Q(1, 10**9), "carrier size")
        require(abs(Q(mass) - 12 * sizes[1] ** 3) < Q(1, 10**8), "cargo mass")
        if latch and locked is None:
            require(drop is not None and i > drop and Q(mass) >= limit and seal == 1, "premature latch")
            locked = i
        require(latch == (locked is not None), "lost receipt")
        if won:
            require(who == 1 and latch and i > locked, "early win")
        done = won
    require(done and pick and drop and locked, "missing delivery")
    expected = site * 2 + 1
    require(all(len(t) == expected for t in timings), "number of passages")
    lead = [p - c for p, c in zip(*timings)]
    require(min(lead) > 0 and sum(lead) == gap, "separated carrier and cargo")
    require(12 * cycle ** (3 * site) < limit <= 12 * cycle ** (3 * (site + 1)), "minimality")
    return dict(site=site, to_index=home, route=[a, b], homes=[u, v], km=km, blocks=blocks,
                limit_kg=limit, scale=str(sizes[0]), kg=str(12 * sizes[1] ** 3),
                seal=timings[1], carrier=timings[0], split_ticks=gap, take=pick,
                drop=drop, receipt=locked, end=len(lines) - 5)


def measure(records):
    results = []
    groups = groupby((s.split() for s in records if s.strip()), key=lambda r: r[0] == "S")
    for head, rows in groups:
        require(head, "header")
        header, = rows
        body, lines = next(groups, (True, []))
        require(not body, "missing rows")
        results.append(run(header, list(lines)))
    require(len(results) == 6, "six routes")
    for site in range(3):
        a, b = results[2*site:2*site+2]
        require((a["site"], a["to_index"], b["site"], b["to_index"]) == (site, 0, site, 1), "order")
        for key in ("route", "homes"):
            require(a[key] == b[key][::-1], "reversed towns")
        for key in ("km", "limit_kg", "scale", "kg", "carrier", "seal", "receipt", "end"):
            require(a[key] == b[key], "directional discrepancy")
    return results


if __name__ == "__main__":
    print(json.dumps(measure(sys.stdin), indent=2, ensure_ascii=False))
