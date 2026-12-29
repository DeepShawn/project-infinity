"""Observe an interrupted circuit, its dark twin and its true repair."""
from math import isclose, sqrt
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

SOURCE = [1, 3, 4, 16, 21, 0]
DARK = [1, 22, 8, 9, 21, 0]
LIGHT = [21, 9, 8, 22, 1, 0]
TARGET = [0, -24, -6, -48]

ENTRY = [("home", "home", "armillary")]
ROUTE = [
    ("map", "orbit-mode:3"), ("desk", "post-example"), ("cut", "post-test"),
    *((f"d{i}", f"port:{j}") for i,j in enumerate(DARK)),
    ("dark", "orbit-retry"),
    *((f"r{i}", f"port:{j}") for i,j in enumerate(LIGHT)),
    ("repaired", "orbit-undo"), ("unfinished", "orbit-recall"), ("recalled", "orbit-back")
]
ROUTE = [(k, "armillary", control) for k, control in ROUTE]


def require(ok, what):
    if not ok:
        raise ValueError("Detour: " + what)


def check_flight(s, path, label, guest=False):
    """Validate the measured light at every port, including the two ends."""
    require(s["mail"] and s["test"] and s["sealed"] and s["guest"] is guest and not s["select"], label+" mode")
    require(s["source"] == SOURCE and s["lost"] == 3 and not s["warning"], label+" circuit")
    require(s["steps"] == path and s["port"] == (path or [0])[-1] and s["count"] == len(path), label+" flight")
    require(len(set(path)) == len(path) and 3 not in path, label+" forbidden station")
    v = s["spin"]
    require(len(v) == 4 and sum(x*x for x in v) == 4 * 3**len(path), label+" norm")
    dot = sum(x*y for x,y in zip(TARGET,v)) / (108 * sqrt(3**len(path)))
    gold, blue = s["power"]
    require(isclose(gold+blue, 1, abs_tol=1e-12) and min(gold,blue) >= 0, label+" lamps")
    require(isclose(2*gold-1, dot, abs_tol=1e-12), label+" interference")
    require(s["solved"] is (path == LIGHT), label+" completion")
    if path == LIGHT:
        require(v == TARGET and gold == 1 and s["kept"], label+" reply")
    if path == DARK:
        require(v == [-x for x in TARGET] and blue == 1, label+" sign")


def states_match(states):
    require(set(states) == {name for name, _, _ in ROUTE}, "steps")
    require(states["map"]["loop"] is False and not states["desk"]["sealed"], "entry")
    s = states["cut"]
    require(s["source"] == s["steps"] == SOURCE and s["lost"] == 3 and s["select"] and s["spin"] == TARGET, "puzzle")
    for i in range(6):
        a, b = states[f"d{i}"], states[f"r{i}"]
        check_flight(a, DARK[:i], "dark prefix "+str(i))
        check_flight(b, LIGHT[:i], "bright prefix "+str(i))
        require(b["hint"] and b["routes"] == 1 and b["next"] == 1 << LIGHT[i], "guide")
        require(not a["kept"] and not b["kept"], "premature reply")
    check_flight(states["dark"], DARK, "dark")
    require(not states["dark"]["kept"], "false success")
    check_flight(states["repaired"], LIGHT, "repaired")
    check_flight(states["unfinished"], LIGHT[:-1], "undone")
    require(states["unfinished"]["kept"] and states["repaired"] == states["recalled"], "recall")
    require(s["raw"] == states["dark"]["raw"] == states["repaired"]["raw"], "three aligned axes")
    print("Detour", s["spin"], states["dark"]["power"], states["repaired"]["power"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "detour.json", "INFINITY_ARMILLARY_TEST", 76)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
