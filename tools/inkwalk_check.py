"""Walk the sample letter with ordinary X11 controls. The reference
path is taken from the independent Prim reconstruction. Measure both the
cell reached and the actual feet of the actor at rest."""
import json
import math
from pathlib import Path
import sys
if __package__:
    from .route_check import MeasuredRoute
    from .wind_check import ENTRY
else:
    from route_check import MeasuredRoute
    from wind_check import ENTRY

BASE = Path(__file__).resolve().parents[1] / "docs/benchmark/inkwalk-0.50.0/layouts.json"
ROUTE = [
    ("desk", "fix", "call-mail"),
    ("choose", "fix", "call-wind"),
    ("start", "windpost", "wind-send"),
    ("cross", "windpost", "wind-right"),
    ("found", "windpost", "wind-invert"),
    ("reply", "windpost", "wind-add"),
    ("adding", "windpost", "wind-sign"),
    ("open", "windpost", "wind-send"),
    ("next", "windpost", "wind-left"),
    ("one", "windpost", "wind-left"),
    ("lined", "windpost", "wind-invert"),
    ("arrived", "windpost", "wind-walk"),
    ("begin", "inkwalk", "pause"),
    ("rest", "inkwalk", "walk-go"),
    ("still", "inkwalk", "walk-help"),
    ("hint", "inkwalk", "walk-n"),
    ("try", "inkwalk", "walk-again"),
]
ORDER = ["n", "n", "e", "cross", "e", "e", "s", "cross", "n", "n"]
ROUTE += [(f"step-{i}", "inkwalk", "walk-"+d) for i, d in enumerate(ORDER)]
ROUTE += [
    ("end", "inkwalk", "walk-return"),
    ("seen", "windpost", "back"),
    ("menu", "fix", "back"),
    ("again", "fix", "back"),
]


def require(condition, message):
    if not condition:
        raise ValueError("Inside the picture: " + message)


def verify(states):
    require(set(states) == {s[0] for s in ROUTE}, "labels")
    require(states["choose"] == states["menu"] and states["desk"] == states["again"], "parent")
    a = states["arrived"]
    require(a["ink"] == a["hit"] == 2052 and a["blue"] == 1026 and a["solved"]
            and a["state"] == states["open"]["state"] and a == states["seen"], "double signature")
    begin = states["begin"]
    require(states["rest"] == dict(begin, paused=True) and states["still"] == begin, "pause")
    require(states["hint"] == dict(begin, hint=0), "first hint")
    require(begin == states["step-0"] and states["try"]["cell"] == [0, 1, 0], "restart")
    reference = json.loads(BASE.read_bytes())["double_signature"]
    path = reference["path"]
    require(len(path) == len(ORDER)+1 and len(set(path)) == len(path), "tree path")
    trace = 0
    last = -1
    across = 0
    for i, k in enumerate(path):
        q = states["end" if i == len(ORDER) else f"step-{i}"]
        w, j = divmod(k, 16)
        z, x = divmod(j, 4)
        trace |= 1 << k
        if i:
            across += int(ORDER[i-1] == "cross")
        require(q["cell"] == [x, z, w] and q["trace"] == trace, "tile")
        require(q["shafts"] == reference["shafts"] and q["shortest"] == 10, "layout")
        require(q["landed"] > last and q["steps"] == i and q["crossed"] == across
                and q["moving"] == q["hint"] == -1 and not q["blocked"]
                and not q["denied"] and not q["paused"], "settle")
        last = q["landed"]
        centre = [(x - 1.5)*2.3, -z*2.3, w*2.3]
        px, py, pz, pw = q["pos"]
        require(abs(py) < .04 and math.dist(centre, [px, pz, pw]) < (1 if q["solved"] else .08),
                "feet do not agree with the paper")
        dx = abs(q["hiddenW"])
        require(dx < .0001 if i and ORDER[i-1] == "cross" else dx > .9999, "fourth rotation")
        require(q["allowed"][4] == (j in reference["shafts"]), "well")
        require(q["left"] == 2 - across, "wells remaining")
        require(q["well"] == ("折返" if i in (4, 8) else "换层"), "well caption")
        require(q["solved"] == (k == 15), "finish")


case = MeasuredRoute(ENTRY, ROUTE, verify, "inkwalk.json", "INFINITY_FIX_TEST", 148)
observe = case.observe
complete = case.complete

if __name__ == "__main__":
    observe(*sys.argv[1:])
