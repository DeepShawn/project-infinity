"""Walk a displayed Wiki link, deliberately miss north, then solve via the mirror."""
from pathlib import Path
import math
import sys
if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from benchmarks.twins import choices, truth

ENTRY = [("home", "home", "wiki")]
OUT = [0, 1, 11, 0]
MISSED = OUT + [21, 14, 0]
MATCH = OUT + [14, 21, 0]
TRIP = [
    ("start", "help", [0]),
    ("help", "close", [0]),
    ("origin", "port:1", [0]),
    ("one", "port:11", OUT[:2]),
    ("two", "port:0", OUT[:3]),
    ("closed", "port:21", OUT),
    ("false", "port:14", MISSED[:5]),
    ("falseTwo", "port:0", MISSED[:6]),
    ("near", "again", MISSED),
    ("back", "hint", OUT),
    ("clue", "port:14", OUT),
    ("mirror", "port:21", MATCH[:5]),
    ("mirrorTwo", "port:0", MATCH[:6]),
    ("arrive", "mail", MATCH),
    ("reply", "close", MATCH),
    ("finish", "launch", MATCH),
]
ROUTE = [
    ("reader", "guide", "wiki-practice"),
    ("lesson", "guide", "wiki-item:1"),
    *((n, "twins", "twin-"+a) for n, a, _ in TRIP),
    ("live", "armillary", "orbit-back"),
    ("practice", "twins", "twin-back"),
    ("resume", "guide", "wiki-exit"),
]


def check(ok, key):
    if not ok:
        raise ValueError("Twin ports: "+key)


def inspect(s, path):
    check(s["path"] == path and s["home"] == path[0], "route")
    offer, closed = choices(path)
    check(s["next"] == sorted(offer) and s["blocked"] == sorted(closed), "neighbours")
    v, angle = truth(path)
    scale = 3**(len(path)-1)*math.sqrt(2)
    check(s["north"] == [round(x*scale) for x in v], "arrow")
    check((angle is None or abs(s["angle"]-angle) < 1e-8)
          and s["solved"] == (len(path) == 7 and angle < 1e-8), "verdict")
    check(not s["moving"] and s["trial"] == -1, "settled")


def states_match(states):
    check(set(states) == {n for n, _, _ in ROUTE}, "screens")
    check(states["reader"]["page"] == "contents", "entry")
    check(states["lesson"]["page"] == "twins" and states["lesson"] == states["resume"], "article")
    for i, (name, _, path) in enumerate(TRIP):
        s = states[name]
        inspect(s, path)
        check(not s["received"], "lesson")
        check(s["page"] == {"help": "Help", "reply": "Mail"}.get(name, "Play"), "panel")
        check(s["guide"] == (i >= 10), "hint switch")
        check(s["clue"] == {"clue": 14, "mirror": 21, "mirrorTwo": 0}.get(name, -1), "mirror")
    check(states["live"]["loop"] and states["live"]["count"] == 0 and
          states["live"]["marks"] == 0, "practice left the real puzzle untouched")
    check(states["practice"] == states["finish"], "return")
    print("Twin ports", states["closed"]["angle"], states["near"]["angle"], states["arrive"]["angle"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "twins.json", "INFINITY_GUIDE_TEST", 100)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
