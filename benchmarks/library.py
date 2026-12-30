"""An independent review of time of flight.

cargo run --locked -q -p inf-game --example library | python3 benchmarks/library.py
"""
from decimal import Decimal as D, localcontext
import json
import sys

SITES = [
    ("奇恒", 1144, 1149, (1148,)),
    ("索娅", 1171, 1174, (1173,)),
    ("凯娅兰", 1133, 1144, (1136, 1140)),
]
SECOND = D(1) / D(31557600)
C = D("9.46073e15") / D("1.495978707e11")


def distance(x, y):
    return sum((a-b)**2 for a, b in zip(x, y, strict=True)).sqrt()


def analytic(k):
    # The relay is (4,-2,5), the receiver is at the origin at t=0 and
    # moves at k/50 in direction (4/5,3/5,0). Solve |x - vt|²=(t-|x|)².
    speed = D(k) / 50
    assert abs(speed) < 1
    reach = D(45).sqrt()
    return reach, 2 * (reach - 2*speed) / (1-speed**2)


def check_speed(k, reflect, arrive):
    first, last = analytic(k)
    assert abs(D(reflect) - first) < D("1e-13")
    assert abs(D(arrive) - last) < D("1e-9")


def inspect(lines):
    with localcontext() as ctx:
        ctx.prec = 52
        return measure(iter(line.split() for line in lines))


def measure(rows):
    result = dict(pairs=0, trips=0, speeds=0, deliveries=0, cities=[])
    site = -1
    max_seconds = D(0)
    seen = set()
    for row in rows:
        if row[0] == "R":
            _, k, reflect, arrive = row
            assert int(k) == result["speeds"]-49
            check_speed(int(k), reflect, arrive)
            result["speeds"] += 1
            continue
        if row[0] == "S":
            assert result["speeds"] == 0
            site += 1
            name, dawn, dusk, need = SITES[site]
            assert row[1:5] == [str(site), name, str(dawn), str(dusk)]
            target = tuple(map(D, row[5:]))
            assert len(target) == 3
            detail = dict(city=name, pairs=0, trips=0, minLoops=32, maxLoops=0)
            result["cities"].append(detail)
            continue
        assert row[0] == "P" and site >= 0 and result["speeds"] == 0
        pair = site, int(row[1]), int(row[2])
        assert pair not in seen and all(0 <= n < 12 for n in pair[1:])
        count = int(row[3])
        seen.add(pair)
        result["pairs"] += 1
        detail["pairs"] += 1
        assert 1 <= count <= 32
        detail["minLoops"] = min(detail["minLoops"], count)
        detail["maxLoops"] = max(detail["maxLoops"], count)
        previous = D(row[4])
        assert dawn*10 <= previous < (dawn+1)*10
        anchor = tuple(map(D, row[5:]))
        assert distance(target, anchor) < C*D("1e-7")
        last = None
        arrived = set()
        for _ in range(count):
            line = next(rows)
            assert len(line) == 16 and line[0] == "L"
            start, mid, end = map(D, line[1:4])
            sender, receiver, before, after = (tuple(map(D,line[j:j+3])) for j in range(4,16,3))
            assert start == previous and start < dusk*10 and start < mid < end
            if last is not None:
                assert last == sender
            # Advance with distances, independently of the fixed point solver.
            mirror = start + distance(sender,anchor)/C
            goal = mirror + distance(receiver,anchor)/C
            error = max(abs(mid-mirror), abs(end-goal)) / SECOND
            max_seconds = max(max_seconds, error)
            assert error < D(".001")
            assert (end - SECOND/10 - mirror)*C < distance(before,anchor)
            assert (end + SECOND/10 - mirror)*C > distance(after,anchor)
            arrived.add(int(goal // 10))
            previous, last = end, receiver
            result["trips"] += 1
            detail["trips"] += 1
        assert previous >= dusk * 10
        assert set(need) <= arrived
        result["deliveries"] += len(need)
    assert (site,result["pairs"],result["speeds"]) == (2,161,99)
    result["largestErrorMicroseconds"] = int((max_seconds * 1000000).to_integral_value())
    return result


if __name__ == "__main__":
    print(json.dumps(inspect(sys.stdin),sort_keys=True,ensure_ascii=False,indent=2))
