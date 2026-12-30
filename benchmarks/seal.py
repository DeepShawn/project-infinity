"""Independently verify the exported stamp graph using integer quadratics.

For each bead and obstacle t=tan(theta/2) runs from 0 to 1. The
squared-distance comparison becomes an integer polynomial. No trig is
needed to decide contact or the passability of an edge.
"""
import json
import sys
from collections import Counter, deque
from itertools import permutations, product
from math import atan, pi, sqrt


START = (1, 2, 3, 4)
GOALS = [(-1, 2, 3, -4), (-1, 2, 3, -4), (3, -2, -1, -4)]
BEADS = ((5, 1, -1, 0), (-1, 4, 1, 0), (1, -2, 3, 0))
STOPS = (
    (),
    ((3, 1, -1, 4), (3, 1, -1, -4)),
    ((-1, -4, -4, 1), (-1, 4, -4, -1),
     (1, -4, -4, -1), (1, 4, -4, 1)),
)
AXES = ((0, 1), (1, 2), (0, 3))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def proper():
    for seq in permutations(START):
        swaps = sum(a > b for i, a in enumerate(seq) for b in seq[i+1:])
        for signs in product((-1, 1), repeat=4):
            if (swaps + signs.count(-1)) % 2 == 0:
                yield tuple(i*j for i, j in zip(seq, signs))


def turn(v, action):
    i, j = AXES[action//2]
    a = list(v)
    sign = 1 if action % 2 == 0 else -1
    a[i], a[j] = -sign*v[j], sign*v[i]
    return tuple(a)


def arc(p, q, action):
    """First contact as a fraction of one positive quarter turn."""
    i, j = AXES[action//2]
    fixed = sum((x-y)**2 for k, (x, y) in enumerate(zip(p, q)) if k not in (i, j))
    base = 4*(fixed + p[i]**2 + p[j]**2 + q[i]**2 + q[j]**2) - 9
    d = p[i]*q[i] + p[j]*q[j]
    h = (p[i]*q[j] - p[j]*q[i]) * (1 if action % 2 == 0 else -1)
    a, b, c = base + 8*d, -16*h, base - 8*d
    # Both detents are clear for these three tables. Adding new peg
    # positions must preserve that property, even for unreachable poses.
    require(c > 0 and a+b+c > 0, "overlapping detent")
    delta = b*b - 4*a*c
    if a <= 0 or not 0 < -b < 2*a or delta < 0:
        return None
    return 4*atan(2*c/(-b + sqrt(delta)))/pi


def blocked(site, frame, action):
    candidates = []
    for i, v in enumerate(BEADS):
        p = tuple(v[abs(k)-1]*(1 if k > 0 else -1) for k in frame)
        for j, q in enumerate(STOPS[site]):
            hit = arc(p, q, action)
            if hit is not None:
                candidates.append((hit, i, j))
    return min(candidates, default=None)


def walk(edges, initial, n):
    queue = deque([initial])
    dist = {initial: 0}
    while queue:
        v = queue.popleft()
        for a in range(n):
            nxt = edges.get((v, a))
            if nxt is not None and nxt not in dist:
                dist[nxt] = dist[v] + 1
                queue.append(nxt)
    return dist


def verify(stream):
    frames = set(proper())
    moulds = {f for f in frames if f[-1] == -4}
    require(len(frames) == 192 and len(moulds) == 24, "orientation set")
    edges = [{} for _ in STOPS]
    values = [{} for _ in STOPS]
    puzzles = [{} for _ in STOPS]
    seen = set()
    codes = set()
    max_error = [0., 0., 0.]
    for row in stream:
        mode, site, pose, *tail = json.loads(row)
        require(type(site) is int and 0 <= site < 3, "site")
        f = tuple(pose)
        require(f in frames, "improper frame")
        if mode == "puzzle":
            route, code = tail
            require(f in moulds and f not in puzzles[site], "mould")
            require(code and code not in codes, "duplicate address")
            codes.add(code)
            puzzles[site][f] = route
            continue
        require(mode == "edge", "row tag")
        a, end, hit, full, spatial = tail
        require(a in range(6) and (site, f, a) not in seen, "duplicate edge")
        seen.add((site, f, a))
        require(turn(f, a) == tuple(end), "applied rotation")
        expected = blocked(site, f, a)
        if expected is None:
            require(hit is None, "false positive")
            edges[site][f, a] = tuple(end)
        else:
            u, i, j = expected
            require(hit is not None and hit[:2] == [i, j], "wrong contact")
            error = abs(u-hit[2])
            require(error < 1e-10, "time of impact")
            max_error[site] = max(max_error[site], error)
        values[site].setdefault(f, (full, spatial))
        require(values[site][f] == (full, spatial), "inconsistent distance")
    require(len(seen) == 3456 and len(codes) == 72, "incomplete graph")
    result = []
    for i, graph in enumerate(edges):
        require(all(graph.get((q, a ^ 1)) == p for (p, a), q in graph.items()), "asymmetric arc")
        start = walk(graph, START, 6)
        xyz = walk(graph, START, 4)
        require(len(start) == 192 and not moulds.intersection(xyz), "chirality")
        goal = walk(graph, GOALS[i], 6)
        remain = walk(graph, GOALS[i], 4)
        require(all(values[i][f] == (goal[f], remain.get(f, 255)) for f in frames), "distance field")
        for f, actions in puzzles[i].items():
            p = START
            for a in actions:
                require((p, a) in graph, "illegal hint")
                p = graph[p, a]
            require(p == f and len(actions) == start[f], "nonminimal hint")
        result.append({
            "site": i, "poses_xyz": len(xyz), "poses_xyzw": len(start),
            "arcs": len(frames)*6, "blocked": len(frames)*6-len(graph),
            "max_error_degrees": max_error[i]*90,
            "story": puzzles[i][GOALS[i]],
            "minimum_moves": dict(sorted(Counter(start[f] for f in moulds).items())),
        })
    return result


if __name__ == "__main__":
    print(json.dumps(verify(sys.stdin), indent=2))
