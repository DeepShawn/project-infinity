"""Transport a compass along the same two loops in each order, undo and recall."""
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "armillary")]
ROUTE = [
    ("map", "orbit-mode:1"), ("init", "loop-stage:2"), ("order", "port:1"),
    ("a", "port:2"), ("b", "port:0"), ("c", "port:12"), ("d", "port:14"),
    ("e", "port:0"), ("solved", "orbit-swap"), ("exchanged", "orbit-undo"),
    ("partial", "orbit-recall"), ("recalled", "orbit-back"),
]
ROUTE = [(name, "armillary", key) for name, key in ROUTE]


def states_match(states):
    def require(ok, why):
        if not ok:
            raise ValueError("Armillary: " + why)

    require(set(states) == {name for name, _, _ in ROUTE}, "steps")
    route = [1, 2, 0, 12, 14, 0]
    reverse = route[3:] + route[:3]
    for i, (name, _, _) in enumerate(ROUTE):
        state = states[name]
        path = {"exchanged": reverse, "partial": reverse[:-1]}.get(name, route[:max(0, i-2)])
        require(state["loop"] == (i != 0) and state["test"] == (2 if i >= 2 else 0), name+" chart")
        require(state["count"] == len(path) and state["steps"] == path, name+" path")
        require(state["port"] == (path or [0])[-1], name+" point")
        require(not state["hint"] and not state["warning"] and state["trial"] == -1, name+" guidance")
        require(state["met"] == (name in ("solved", "recalled")), name+" solved")
        require(state["marks"] == int(i >= 8) and state["kept"] == [False, False, i >= 8, False],
                name+" record")
    a, b = states["solved"], states["exchanged"]
    require(a == states["recalled"], "recall")
    require(a["raw"] == [-521, 521, -400, -600] and b["raw"] == [-521, 521, -600, -400], "direction")
    require(a["error"] == 0 and abs(b["error"] - 15.76872569) < 1e-7, "miss")
    require(a["angle"] == b["angle"] and abs(a["angle"] - 44.383213) < 1e-5, "angle")
    require(a["bearing"][:2] == b["bearing"][:2] and a["bearing"][2] != 0
            and abs(a["bearing"][2] + b["bearing"][2]) < 1e-12, "depth")
    print("Compass", a["raw"], b["raw"], "gap", b["error"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "compass.json", "INFINITY_ARMILLARY_TEST", 49)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
