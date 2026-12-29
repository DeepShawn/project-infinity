"""Six-edge detours on the 24-cell. Carry all three axes independently
and reconstruct the sign by continuity. A valid replacement additionally
has to use distinct stations and to avoid the failed station.
"""
from collections import Counter,defaultdict
from math import dist
import json
import sys

if __package__:
    from .armillary import Reader,check
    from .spin import walk_six,address
else:
    from armillary import Reader,check
    from spin import walk_six,address


def solve():
    atlas = {}
    groups = defaultdict(list)
    for route, _, q in walk_six():
        if len(set(route)) != 6:
            continue
        signal = tuple(round(54 * x) for x in q)
        check(dist(q,tuple(a / 54 for a in signal)) < 1e-12, "off the spin lattice")
        check(route not in atlas,"duplicate circuit")
        atlas[route] = signal
        groups[signal].append(route)
    return atlas, groups


def report(stream):
    rows = Reader(stream) if stream is not None else None
    atlas,groups = solve()
    hist = Counter()
    prefixes = choices = opposite = 0
    for route,signal in sorted(atlas.items()):
        total = 0
        for dark in route[:5]:
            alternatives = [p for p in groups[signal] if dark not in p]
            n = len(alternatives)
            hist[n] += 1
            if rows:
                vals = list(map(int,rows.pop("C",3)))
                check(vals == [address(route),dark,n],"bad closure")
            if not n:
                continue
            opposite += sum(dark not in p for p in groups.get(tuple(-x for x in signal),()))
            total += 1
            allowed = defaultdict(list)
            for path in alternatives:
                for length in range(7):
                    allowed[path[:length]].append(path)
            for head,solutions in sorted(allowed.items()):
                if rows:
                    row = list(map(int, rows.pop("P",4)))
                    steps = set(p[len(head)] for p in solutions if len(head)<6)
                    check(row==[len(head),address(head),len(solutions),sum(1<<s for s in steps)],"bad prefix")
                prefixes += 1
        check(total > 0, "a composer has no playable letter")
        choices += total
    if rows:
        check(not rows.row,"excess rows")
    return dict(simple=len(atlas),signals=len(groups),cuts=sum(hist.values()),possible=choices,
                pairs=sum(k*v for k,v in hist.items()),wrongSign=opposite,prefixes=prefixes,
                distribution={str(k):v for k,v in sorted(hist.items())})


if __name__ == "__main__":
    print(json.dumps(report(sys.stdin),indent=2))
