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
    ("end", "inkwalk", "walk-shadow"),
    ("shadow-start", "inkshadow", "shadow-wait"),
    ("shadow-wait", "inkshadow", "shadow-wait"),
    ("shadow-late", "inkshadow", "shadow-help"),
    ("shadow-recover", "inkshadow", "shadow-undo"),
    ("shadow-again", "inkshadow", "shadow-help"),
]
PLACES = ["t4", "t8", "t9", "wait", "t25", "t26", "t27", "t31", "wait", "wait"]
ROUTE += [(f"shadow-{i}", "inkshadow", "shadow-"+d) for i, d in enumerate(PLACES)]
ROUTE += [
    ("paired", "inkshadow", "shadow-post"),
    ("letter", "shadowpost", "duet-reply"),
    ("answer", "shadowpost", "back"),
    ("safe", "inkshadow", "shadow-post"),
    ("again-alone", "shadowpost", "back"),
    ("retained", "inkshadow", "shadow-wait"),
    ("outside", "inkwalk", "walk-return"),
    ("seen", "windpost", "back"),
    ("menu", "fix", "back"),
    ("again", "fix", "back"),
]


def require(condition, message):
    if not condition:
        raise ValueError("Inside the picture: " + message)


def verify_chase(states, path):
    file = BASE.parents[1] / "inkshadow-0.52.0" / "appointments.json"
    ref = json.loads(file.read_bytes())["signatures"][0]
    require(states["end"] == states["outside"], "changed old walk")
    short = dict(canReply=True, include=False, requested=False)
    require(short == states["letter"] == states["again-alone"], "reply leaked")
    require(states["answer"] == dict(short, include=True), "opt in")
    require(states["paired"] == states["safe"] == states["retained"], "changed replay")
    old, stars, live = ref["echo"], ref["meetings"], ref["hints"]
    require(old == path and len(live) == len(PLACES)+1, "wrong reference")
    q = states["shadow-start"]
    require(q["old"] == path and q["stars"] == stars and q["live"] == [0], "start")
    require(states["shadow-wait"] == dict(q, beat=1, shadow=old[1], live=[0, 0]), "first wait")
    late = dict(q, beat=2, shadow=old[2], live=[0, 0, 0], possible=False)
    require(states["shadow-late"] == late, "missed deadline")
    require(ref["recovery"] == 1 and states["shadow-recover"] == dict(
        states["shadow-wait"], live=late["live"]), "last viable beat")
    require(states["shadow-again"] == dict(q, live=late["live"]), "rewind")
    caught = 0
    for t, k in enumerate(live):
        v = states["paired" if t == len(PLACES) else f"shadow-{t}"]
        require(v["old"] == old and v["stars"] == stars and not v["omitted"], "history")
        require(v["beat"] == t and v["here"] == k and v["shadow"] == old[t], "clock")
        require(v["live"] == (late["live"] if not t else live[:t+1]), "fork")
        if t and live[t-1] != k:
            require(states[f"shadow-{t-1}"]["open"] >> k & 1, "closed street")
        if [t, k] in stars:
            require(k ^ old[t] == 16, "not on opposite sheets")
            caught += 1
        require(v["caught"] == caught and v["solved"] == (caught == 2), "stamp")
        require(v["possible"] and not v["denied"] and v["hint"] == (-1 if t else live[1]), "hint")
    require(caught == 2, "missing light")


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
    verify_chase(states, path)


case = MeasuredRoute(ENTRY, ROUTE, verify, "inkwalk.json", "INFINITY_FIX_TEST", 148)
observe = case.observe
complete = case.complete

if __name__ == "__main__":
    observe(*sys.argv[1:])
