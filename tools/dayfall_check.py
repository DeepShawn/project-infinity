"""Measure a site, tap the physical clock strip, keep a half sun, and compare."""
import sys
from math import dist

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "rooms"), ("rooms", "atlas", "umbra")]
STEPS = [
    ("desk", "umbra", "day-book"),
    ("blank", "umbra", "sun-east"),
    ("lens", "explore", "sun-view"),
    ("street", "explore", "sun-view"),
    ("aimed", "explore", "sun-time"),
    ("half", "explore", "sun-take"),
    ("album", "umbra", "day-east"),
    ("same", "umbra", "back"),
]


def states_match(state):
    def check(ok, why):
        if not ok:
            raise ValueError("Eclipse on foot: "+why)

    check(set(state) == {x[0] for x in STEPS}, "route")
    desk = state["desk"]
    check(desk["ready"] and desk["time"] == 383 and not desk["dayBook"]
          and desk["prints"] == [-1]*3 and desk["light"][2] == -1, "original")
    check(state["blank"] == dict(desk, dayBook=True), "open")
    a = state["lens"]
    check(a["can"] and a["open"] and a["lens"] and a["second"] == 383
          and not a["take"] and .17 < a["area"] < .19, "starting observer")
    for key in ("street", "aimed", "half"):
        o = state[key]
        check(o["can"] and o["open"] and (o["lens"] == (key != "street"))
              and dist(a["eye"], o["eye"]) < 2, key)
        if key != "half":
            check(o["second"] == 383 and abs(o["area"]-a["area"]) < .001, key+" clock")
    b = state["half"]
    check(b["second"] in (408, 409, 410) and b["take"] and .485 <= b["area"] <= .515, "new angle")
    t = b["second"]
    q = state["album"]
    check(q["prints"] == [t, -1, -1] and q["time"] == t and q["dayBook"]
          and not q["damaged"] and q["selected"] == 0, "keep")
    check(state["same"] == dict(q, dayBook=False), "compare")
    check(1e-9 < abs(q["light"][0]-b["area"]) < .002, "tower and street parallax")


case = MeasuredRoute(ENTRY, STEPS, states_match, "dayfall.json", "INFINITY_DAYFALL_TEST", 105)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
