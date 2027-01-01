"""Recover the graph from both pens alone. Prim's cut rule builds each
tree without sorting the game's candidate list or using union-find. A
separate tree traversal reconstructs every hop in the reported solution."""
from collections import Counter
from itertools import product
import json
import sys


def need(ok, text):
    if not ok:
        raise ValueError(text)


def counts(raw):
    need(len(raw) == 531 and raw[0] == 1 and raw[1] < 3 and raw[2] < 2, "INK2 header")
    # Coordinates are deliberately in paper order here. Translate to maze
    # order only when querying a tile, not when ingesting each pen.
    marks = [set(), set()]
    for i, byte in enumerate(raw[3:]):
        for j in range(4):
            y, x = divmod(4*i+j, 48)
            for pen in (0, 1):
                if byte & (1 << (2*j+pen)):
                    marks[pen].add((x, y))
    need(all(marks), "one missing pen")
    tiles = []
    for i in range(16):
        x = i % 4 * 12
        y = (3 - i//4)*11
        square = set(product(range(x, x+12), range(y, y+11)))
        row = [len(s & square) for s in marks]
        row.append(len(marks[0] & marks[1] & square))
        for dx, dy in ((1, 0), (0, -1)):
            for s in marks:
                edge = {(a+dx, b+dy) for a, b in square & s} - square
                row.append(len(s & edge))
        tiles.append(row)
    return tiles


def wells(data):
    def dist(i, j):
        return abs(i//4 - j//4) + abs(i % 4 - j % 4)

    def rank(pair):
        a, b = (data[i] for i in pair)
        return (int(a[2] > 0)+int(b[2] > 0), a[2]+b[2],
                sum(a[:2])+sum(b[:2]), -pair[0], -pair[1])

    pairs = [(i, j) for i in range(16) for j in range(16)
             if i % 4 < 2 <= j % 4 and dist(i, 0) > 1
             and dist(j, 15) > 1 and dist(i, j) > 2]
    return list(max(pairs, key=rank))


def forest(data):
    """At each step take the best edge leaving the part already built."""
    tree = set()
    for col, start, size in ((0, 0, 8), (0, 2, 8), (1, 0, 16)):
        known = {start}
        while len(known) < size:
            options = []
            for i in known:
                for j in (i-4, i-1, i+1, i+4):
                    if j < 0 or j >= 16 or j in known:
                        continue
                    lo, hi = sorted([i, j])
                    vertical = hi-lo == 4
                    if not vertical and (lo//4 != hi//4 or (not col and lo % 4 == 1)):
                        continue
                    key = (-data[lo][3+2*vertical+col], -data[lo][col]-data[hi][col], lo, hi)
                    options.append((key, lo, hi, j))
            _, lo, hi, j = min(options)
            tree.add((lo + 16*col, hi + 16*col))
            known.add(j)
    need(len(tree) == 29, "component sizes")
    return tree


def reach(edges):
    parents = {0: -1}
    todo = [0]
    while todo:
        k = todo.pop()
        for a, b in edges:
            if k == a or k == b:
                n = b if k == a else a
                if n not in parents:
                    parents[n] = k
                    todo.append(n)
    return parents


def check(line):
    name, raw, *tail = line.split()
    given = list(map(int, tail))
    tiles = counts(bytes.fromhex(raw))
    need(given[:112] == sum(tiles, []), "area, overlap and border counts")
    ports = wells(tiles)
    need(given[144:146] == ports, "shaft placement")
    streets = forest(tiles)
    need(len(reach(streets)) == 8, "either bank has a shortcut")
    links = [(i, i+16) for i in ports]
    for arc in links:
        need(15 not in reach(streets | {arc}), "either shaft is dispensable")
    edges = streets | set(links)
    mask = [0]*32
    for a, b in edges:
        mask[a] += {1: 1, 4: 2, 16: 4}[b-a]
    need(given[112:144] == mask, "passages")
    parents = reach(edges)
    need(len(parents) == 32 and len(edges) == 31, "spanning tree")
    path = [15]
    while path[0] != 0:
        path.insert(0, parents[path[0]])
    need(path == given[146:], "unique solution")
    need(sum(abs(a-b) == 16 for a, b in zip(path, path[1:])) == 2, "layer changes")
    return int(name), tuple(mask), tuple(ports), path


def report(rows):
    ways = Counter()
    pairs = set()
    shapes = set()
    record = {}
    for i, row in enumerate(rows):
        name, graph, shafts, path = check(row)
        need(i == name and name < 386, "case order")
        pairs.add(shafts)
        shapes.add(graph)
        ways[len(path)-1] += 1
        if i == 385:
            record = {"shafts": shafts, "path": path, "faces": graph}
    need(bool(record) and len(shapes) > 100, "missing sample or insufficient variation")
    return {"cases": sum(ways.values()), "distinct": len(shapes), "well_pairs": len(pairs),
            "face_masks": sum(ways.values())*32, "lengths": dict(sorted(ways.items())),
            "double_signature": record}


if __name__ == "__main__":
    print(json.dumps(report(sys.stdin), indent=2))
