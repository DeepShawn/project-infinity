"""Group endpoints by absolute active second independently of the rolling log."""
import json
import sys
from collections import defaultdict
from math import ceil

SECOND = 1_000_000
WINDOW = 1800
CASES = ("exact", "coarse", "cut", "hitch", "long", "evict", "back")


def check(source):
    cases, active = {}, None
    for line in source:
        op, *values = line.split()
        if op == "test":
            assert active is None and values[0] not in cases
            active = values[0]
            elapsed = alerts = samples = 0
            previous = None
            data, measured = defaultdict(list), []
        elif op == "pause":
            previous = None
        elif op == "warning":
            alerts += 1
        elif op == "at":
            t, q = map(int, values)
            samples += 1
            if previous is not None and previous[0] <= t:
                gap = t - previous[0]
                elapsed += gap
                number = max(1, (elapsed + SECOND - 1) // SECOND)
                data[number].append((gap, previous[1] != q, alerts, previous[1], q))
                alerts = 0
            previous = t, q
        elif op == "bin":
            measured.append([int(x) for x in values])
        elif op == "report":
            last = elapsed // SECOND
            first = max(1, last - WINDOW + 1)
            expected = []
            # A completely empty second has the state before the next
            # measured interval arrives. Work backwards across long stalls.
            earlier = None
            for k in range(last + 1, first - 1, -1):
                events = data.get(k, ())
                if events:
                    earlier = events[0][3]
                if k <= last:
                    gaps = [e[0] for e in events]
                    expected.append([len(gaps), max(gaps, default=0), sum(g > 100_000 for g in gaps),
                                     gaps.count(0), sum(e[1] for e in events), sum(e[2] for e in events),
                                     events[-1][-1] if events else earlier])
            expected.reverse()
            assert len(expected) == len(measured)
            for second, (a, b) in enumerate(zip(expected, measured), first):
                assert a == b, (active, second, a, b)
            counts = sorted(s[0] for s in expected)
            n = len(expected)
            summary = [elapsed, n, sum(counts), counts[ceil(n / 2)-1], counts[ceil(n / 20)-1],
                       max(row[1] for row in expected), *(sum(row[j] for row in expected) for j in [2, 4, 5])]
            assert list(map(int, values)) == summary, (active, summary, values)
            cases[active] = dict(submissions=samples, elapsed_us=elapsed, rows=n, empty=counts.count(0),
                                 intervals=summary[2], median=summary[3], low_5=summary[4],
                                 peak_us=summary[5], slow=summary[6], changes=summary[7], alerts=summary[8])
            active = None
        else:
            raise ValueError(op)
    assert active is None and tuple(cases) == CASES
    return cases


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin), indent=2))
