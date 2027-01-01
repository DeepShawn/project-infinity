"""Compare actual browser and native observations of the two-signature chase.

Run with any number of live.json / inkwalk.json files from the official
workflows. The reference road faces come from the independent ink checker.
"""
import hashlib
import json
from pathlib import Path
import sys

if __package__:
    from .inkshadow import choose, need, reverse_layers
else:
    from inkshadow import choose, need, reverse_layers

BASE = Path(__file__).resolve().parents[1] / "docs/benchmark"
CAP = 32 << 20


def read(file):
    with Path(file).open("rb") as f:
        body = f.read(CAP + 1)
    need(0 < len(body) <= CAP, "report size")
    return json.loads(body)


def graph():
    reference = read(BASE / "inkwalk-0.50.0/layouts.json")["double_signature"]
    masks = [0]*32
    roads = [set() for _ in masks]
    for a, bits in enumerate(reference["faces"]):
        for flag, step in ((1, 1), (2, 4), (4, 16)):
            if bits & flag:
                b = a + step
                masks[a] |= 1 << b
                masks[b] |= 1 << a
                roads[a].add(b)
                roads[b].add(a)
    return reference, masks, roads


def common(raw):
    if "inkshadow" in raw:
        need(raw["complete"] and not raw["errors"], "unfinished browser run")
        need(any(t == {"key": "inkshadow", "reason": "net::ERR_INTERNET_DISCONNECTED"}
                 for t in raw["transport"]), "missing disconnected probe")
        for name in ("start", "paired", "finish"):
            need(any(t["name"] == "offline-shadow-"+name and not t["online"]
                     and t["screen"] == "inkshadow" for t in raw["steps"]), "offline image")
        v = raw["inkshadow"]
        need(len(v["stamps"]) == 11, "browser route length")
        return [v["stamps"][0], v["missed"], v["saved"], *v["stamps"][1:]]
    s = raw["states"]
    need(s["arrived"] == s["seen"] and s["end"] == s["outside"], "native return")
    return [s["shadow-start"], s["shadow-late"], s["shadow-recover"],
            *(s[f"shadow-{t}"] for t in range(1, 10)), s["paired"]]


def canonical(value):
    # JSON booleans must remain distinct from integer counters.
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")


def verify(sequence):
    layout, masks, roads = graph()
    old = layout["path"]
    _, stars = choose(roads, layout["shafts"], old)
    stages = reverse_layers(roads, stars)
    fresh = read(BASE / "inkshadow-0.52.0/appointments.json")["signatures"][0]["hints"]
    need(len(sequence) == len(fresh)+2 == 13, "checkpoint count")
    for j, v in enumerate(sequence):
        if j in (1, 2):
            t, live = 3-j, [0, 0, 0]
        else:
            t = 0 if j == 0 else j-2
            live = fresh[:t+1]
        k = live[t]
        caught = sum(i <= t and live[i] == goal for i, goal in stars)
        expected = dict(beat=t, here=k, shadow=old[t], old=old, live=live, omitted=0,
                        stars=stars, caught=caught, possible=k in stages[t], open=masks[k],
                        hint=-1, denied=False, solved=caught == 2)
        need(canonical(v) == canonical(expected), f"checkpoint {j}")
    return hashlib.sha256(canonical(sequence)).hexdigest()


def compare(reports):
    result = []
    for report in reports:
        entries = common(read(report))
        result.append(verify(entries))
    need(result and len(set(result)) == 1, "missing or different routes")
    return {"runs": len(result), "observations": len(result)*13,
            "adjacencyBits": len(result)*13*32, "routeSha256": result[0]}


if __name__ == "__main__":
    print(json.dumps(compare(sys.argv[1:]), indent=2))
