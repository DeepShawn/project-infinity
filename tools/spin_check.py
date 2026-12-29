"""Observe a pair of opposite spin lifts and a calibrated phase shift."""
import sys
from math import isclose, sqrt

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "armillary")]
FIRST = [1, 2, 4, 16, 21, 0]
SECOND = [1, 15, 6, 8, 10, 0]
ROUTE = [
    ("map", "orbit-mode:2"), ("init", "beam-stage:4"),
    *((f"reference{i}", f"port:{j}") for i,j in enumerate(FIRST)),
    ("closed", "beam-keep"),
    *((f"voyage{i}", f"port:{j}") for i,j in enumerate(SECOND)),
    ("recombined", "phase-light"), ("quarter", "phase-light"),
    ("inverted", "beam-clear"), ("cleared", "orbit-back"),
]
ROUTE = [(name, "armillary", key) for name, key in ROUTE]


def states_match(states):
    def require(ok, why):
        if not ok:
            raise ValueError("Spin: " + why)

    require(set(states) == {name for name, _, _ in ROUTE}, "steps")
    require(states["map"]["loop"] is False and states["init"]["test"] == 0, "entry")
    for i,(name, _, _) in enumerate(ROUTE[1:], 1):
        s = states[name]
        path = [] if i < 2 else FIRST[:i-2] if i <= 8 else SECOND[:i-9]
        arm = FIRST if 9 <= i <= 17 else []
        phase = min(2, max(0, i-15))
        require(s["light"] and s["test"] == (0 if i == 1 else 4) and not s["warning"], name+" mode")
        require(s["steps"] == path and s["port"] == (path or [0])[-1] and s["count"] == len(path), name+" flight")
        require(s["arm"] == arm and s["phase"] == phase and s["marks"] == 0, name+" reference")
        a, b = s["reference"], s["spin"]
        require(a == ([18, -36, 0, -36] if arm else [2, 0, 0, 0]), name+" sign")
        require(len(b) == 4 and sum(x*x for x in b) == 4 * 3**len(path), name+" norm")
        dot = sum(x*y for x,y in zip(a,b)) / (4 * sqrt(3**(len(path)+len(arm))))
        gold, blue = s["power"]
        require(isclose(gold+blue, 1, abs_tol=1e-12) and 0 <= gold <= 1 and 0 <= blue <= 1, name+" power")
        require(isclose(2*gold-1, dot * (1, 0, -1)[phase], abs_tol=1e-12), name+" interference")
    a, b = states["closed"], states["recombined"]
    require(a["spin"] == [18,-36,0,-36] and b["spin"] == [-18,36,0,36], "rotors")
    require(a["raw"] == b["raw"] and b["power"] == [0,1], "same compass")
    require(states["inverted"]["power"] == [1,0], "phase reversal")
    print("Spin", a["spin"], b["spin"], "power", b["power"], states["inverted"]["power"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "spin.json", "INFINITY_ARMILLARY_TEST", 72)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
