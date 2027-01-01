"""Reconstruct the roads from INK2 and flood time layers one beat at a time.
Input is the text output of the Rust inkwalk example with --shadow.
The checker receives neither open faces, targets' costs nor hints as input to
its search. It uses Python sets instead of the engine's bitset distances.
"""
from collections import Counter
import json
import sys

if __package__:
    from .inkwalk import counts, forest, need, wells
else:
    from inkwalk import counts, forest, need, wells


def street(raw):
    tiles = counts(raw)
    ports = wells(tiles)
    rows = [set() for _ in range(32)]
    for a, b in forest(tiles) | {(i, i+16) for i in ports}:
        rows[a].add(b)
        rows[b].add(a)
    # In a tree, repeatedly prune leaves other than the two endpoints.
    keep = set(range(32))
    while dead := {v for v in keep-{0, 15} if len(rows[v] & keep) < 2}:
        keep -= dead
    path = [0]
    while path[-1] != 15:
        following, = (rows[path[-1]] & keep) - set(path)
        path.append(following)
    return rows, ports, path


def flood(roads, start, length):
    layers = [{start}]
    for _ in range(length):
        layers.append(layers[-1].union(*(roads[k] for k in layers[-1])))
    return layers


def first(layers, tile):
    return next(i for i, layer in enumerate(layers) if tile in layer)


def choose(roads, ports, echo):
    old = set(echo)
    f = flood(roads, 0, len(echo)-1)
    candidates = []
    for i in range(2, len(echo)-3):
        a = echo[i]-16
        if a not in f[i] or a in f[1] or a % 4 > 1:
            continue
        route = flood(roads, a, len(echo)-1-i)
        for j in range(i+3, len(echo)):
            b = echo[j]+16
            if b not in route[j-i] or b in route[2] or b % 4 < 2:
                continue
            d0, d1 = first(f, a), first(route, b)
            wells_used = len({a, b-16} & set(ports))
            on_route = len({a, b} & old)
            rank = (wells_used, on_route, j-d0-d1, -d1, -d0, i, j)
            candidates.append((rank, [[i, a], [j, b]]))
    need(bool(candidates), "no reachable meeting pair")
    return min(candidates)


def reverse_layers(roads, meetings):
    # A legal position has to admit *both* subsequent contacts. Start
    # from the last stamp. Only one position survives a deadline.
    times = dict(meetings)
    last = meetings[-1][0]
    remaining = [{times[last]}]
    for i in reversed(range(last)):
        curr = remaining[-1].union(*(roads[t] for t in remaining[-1]))
        if i in times:
            curr &= {times[i]}
        remaining.append(curr)
    return list(reversed(remaining))


def inspect(graph, turns, result):
    roads, ports, path = graph
    need(type(result) is list and len(result) == 5, "record")
    omitted, recovery, old, contacts, suggested = result
    need(type(omitted) is int and type(recovery) is int, "counters")
    for route in old, suggested:
        need(type(route) is list and 1 <= len(route) <= 33 and
             all(type(i) is int and 0 <= i < 32 for i in route), "footsteps")
    need(type(contacts) is list and len(contacts) == 2 and all(
        type(star) is list and len(star) == 2 and all(type(i) is int for i in star)
        for star in contacts), "contacts")
    # The four fixtures repeat the first edge. Each overrun therefore
    # removes two entries from that initial prefix.
    original = [0] + [path[1], 0]*turns + path[1:]
    removal = max(0, len(original)-33)
    removal += removal % 2
    need(omitted == removal and old == original[removal:], "lost footsteps")
    rank, expected = choose(roads, ports, old)
    need(expected == contacts, "noncanonical or unreachable appointment")
    stages = reverse_layers(roads, contacts)
    need(0 in stages[0] and len(suggested) == len(stages), "wrong ending beat")
    need(recovery == max(i for i in range(contacts[0][0]) if 0 in stages[i]), "unsafe undo")
    need(suggested[0] == 0, "wrong start")
    for i, tile in enumerate(suggested):
        need(tile in stages[i], "hint ends in an impossible future")
        if i:
            prev = suggested[i-1]
            need(prev == tile or tile in roads[prev], "jump through wall")
        if i in dict(contacts):
            need(abs(tile-old[i]) == 16, "not on opposite papers")
    return rank, stages


def report(lines):
    counts_by_type = Counter()
    count = 0
    ignored = 0
    states = 0
    signatures = []
    sample = None
    for row in lines:
        need(len(row) < 2048, "oversized record")
        k, raw, extra, payload = row.split(' ', 3)
        turns = int(extra)
        need(count < 4*386 and (int(k), turns) == (count//4, [0, 1, 4, 41][count%4]), "order")
        if not turns:
            current = raw
            graph = street(bytes.fromhex(raw))
        need(raw == current, "ink changed")
        result = json.loads(payload)
        rank, stages = inspect(graph, turns, result)
        if not turns:
            counts_by_type[str(2-rank[0])] += 1
        count += 1
        states += sum(len(s) for s in stages)
        ignored += result[0]
        if int(k) == 385:
            signatures.append({"bounces": turns, "omitted":result[0], "recovery":result[1],
                               "echo":result[2], "meetings":result[3], "hints":result[4]})
            sample = graph[1]
    need(count == 4*386 and sample is not None, "incomplete runs")
    return {"trails": count, "plates": count//4, "solvableStates": states,
            "trimmedSteps": ignored, "offShaftTargets": dict(sorted(counts_by_type.items())),
            "signatureWells": sample, "signatures": signatures}


if __name__ == "__main__":
    print(json.dumps(report(sys.stdin), indent=2))
