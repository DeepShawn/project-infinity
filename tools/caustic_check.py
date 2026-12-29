"""Compare the actual camera with an integer elimination and independent orbits."""
from functools import lru_cache
from pathlib import Path
import math
import sys

if __package__:
    from .route_check import MeasuredRoute
    from .narrows_check import TIMES, independent, inspect_course
else:
    from route_check import MeasuredRoute
    from narrows_check import TIMES, independent, inspect_course
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from benchmarks.caustic import expose

ENTRY = [("home", "home", "braid"), ("chart", "braid", "caustic")]
LENS = [
    ("start", "task:1"), ("tilt", "y:0"), ("pair", "shoot"), ("saved", "next"),
    ("past", "recall"), ("again", "task:4"), ("boat", "x:0"), ("west", "y:1"),
    ("ready", "table"), ("list", "echo:7"), ("flash", "shoot"), ("photo", "guide"),
    ("guide", "close"), ("back", "back"), ("sky", "glass"), ("magnifier", "task:5"),
    ("vacant", "dock"),
]
PORT = [("empty", "trip:2"), ("moon", "angle:0"), ("flight", "back")]
FREE = [
    ("linked", "guest"), ("star", "guest"), ("vessel", "task:4"),
    ("restart", "recall"), ("restored", "back"),
]
ROUTE = [(name, "caustic", "lens-"+key) for name, key in LENS]
ROUTE += [(name, "narrows", "burn-"+key) for name, key in PORT]
ROUTE += [(name, "caustic", "lens-"+key) for name, key in FREE]
WIDTH = (None, .01, .12, .1, .12, .12)
TARGET = (5, 2, 3, 2, 3, 0)
EPS = 1e-9
catalogue = lru_cache(maxsize=1)(independent)


def require(condition, message):
    if not condition:
        raise ValueError("Camera: " + message)


def signal(speed, heading):
    if (speed, heading) == (0, 0):
        return [(7, 0.)]
    require(type(speed) is type(heading) is int and 0 <= heading < 72, "burn")
    row = catalogue().get((speed, heading*5))
    require(row is not None, "flight")
    pulses = [(i, float(row[k])) for i, k in enumerate(TIMES) if float(row[k]) > 0]
    return sorted(pulses, key=lambda p: p[1]) or [(6, 0.)]


def inspect_plate(v):
    span, x, y = v["source"]
    task = v["task"]
    require(type(span) is type(x) is type(y) is type(task) is int and 0 <= task <= 5 and
            0 <= span <= 3 and -32 <= x <= 32 and -24 <= y <= 24, "dial")
    require(v["edges"] == 384 and not v["running"], "settled sky")
    require(task == 5 or v["burn"] == ([86, 1] if task == 4 else [0, 0]), "lamp")
    images = expose(span, x, y)
    pulses = signal(*v["burn"])
    events = sorted(((i, j, t + 4*delay) for i, (_, t) in enumerate(pulses)
                     for j, (_, _, _, delay) in enumerate(images)), key=lambda e: e[2])
    require(0 <= v["focus"] < len(images), "path index")
    for key, rows, exact in (("images", images, 0), ("pulses", pulses, 1), ("events", events, 2)):
        for capture, truth in zip(v[key], rows, strict=True):
            for k, (a, b) in enumerate(zip(capture, truth, strict=True)):
                tol = 2e-8 if key == "images" and k == 2 else 1e-9
                require(a == b if k < exact else math.isclose(a, b, abs_tol=tol, rel_tol=0), key)
    clock = v["t"]
    require(0 <= clock <= v["duration"] and abs(v["duration"]-events[-1][2]) < EPS, "clock")
    start = clock-WIDTH[task] if task else 0.
    lit = [[i, j] for i, j, t in events if start-EPS <= t <= clock+EPS]
    require(v["lit"] == lit, "shutter")
    if task == 1:
        result = {j for _, j in lit if images[j][2] > 0}
    elif task == 2:
        result = {j for _, j in lit if images[j][2] < 0 and 4*images[j][3] >= 1.8-EPS}
    elif task == 3:
        result = {images[j][2] > 0 for _, j in lit if abs(images[j][2]) >= 5-EPS}
    elif task == 4:
        result = {i for i, _ in lit}
    else:
        result = {(i, j) for i, j in lit}
    require(v["score"] == len(result) and v["ready"] is (len(result) == TARGET[task] and task != 5), "score")


def states_match(states):
    require(set(states) == {name for name, _, _ in ROUTE}, "steps")
    for name, view, _ in ROUTE:
        if view == "narrows":
            inspect_course(states[name], catalogue())
        else:
            inspect_plate(states[name])
    require(states["start"]["album"] == 0 and len(states["start"]["images"]) == 3, "new")
    require(not states["tilt"]["ready"] and states["pair"]["source"] == [2, 7, 0], "axis")
    require(states["pair"]["ready"] and states["pair"]["t"] == 0 and states["saved"]["album"] == 1, "twins")
    require(not states["past"]["ready"] and states["again"]["t"] == 0, "replay")
    require(states["ready"]["source"] == [1, 5, 8] and not states["ready"]["lit"], "fixed grid")
    f = states["flash"]
    require(f["t"] == f["events"][6][2] and f["focus"] == 1 and f["table"], "row")
    require(f["ready"] and f["lit"] == [[0, 3], [2, 0], [1, 1]], "three pulses")
    photo = states["photo"]
    require(photo == dict(f, album=2, record=f["source"]), "save")
    require(states["guide"] == dict(photo, guide=True) and states["back"] == photo, "guide")
    require(states["sky"] == dict(photo, table=False) and states["magnifier"]["glass"], "telescope")
    boat = states["flight"]
    require(boat["speed"] == 86 and boat["angle"] == 5, "station")
    attached = states["linked"]
    require(attached["burn"] == attached["guest"] == [86, 1] and attached == states["vessel"], "reconnect")
    require(attached["pulses"] == f["pulses"] and [t for _, t in f["pulses"]] ==
            sorted(t for t in boat["times"] if t > 0), "transfer")
    require(states["star"] == dict(states["vacant"], guest=[86, 1]), "detach")
    require(states["restored"] == dict(states["sky"], guest=[86, 1]), "recall image")
    print("Camera", f["t"], f["events"][6][2]-f["events"][4][2], f["lit"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "caustic.json", "INFINITY_CAUSTIC_TEST", 97)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
