"""Carry the measured turn of a real triangle into a torque-free craft."""
import math
import sys

if __package__:
    from .route_check import MeasuredRoute
    from .twins_check import inspect
else:
    from route_check import MeasuredRoute
    from twins_check import inspect

START = [("home", "home", "wiki")]
OUTWARD = [0, 1, 11, 0]
LINE = [1, 2, 3, 4, 9, 14, 13, 12, 11, 6, 5, 0]
STEPS = [
    ("index", "guide", "wiki-practice"),
    ("article", "guide", "wiki-item:1"),
    *((f"port{i}", "twins", f"twin-port:{p}") for i, p in enumerate(OUTWARD[1:])),
    ("needle", "twins", "twin-dock"),
    ("craft", "righting", "keel-help"),
    ("pilot", "righting", "keel-close"),
    *((f"step{i}", "righting", f"keel-p:{p}") for i, p in enumerate(LINE)),
    ("docked", "righting", "keel-replay"),
    ("logbook", "righting", "keel-return"),
    ("return", "righting", "keel-leave"),
    ("harbour", "twins", "twin-back"),
    ("back", "guide", "wiki-exit"),
]


def check(ok, name):
    if not ok:
        raise ValueError("Incorrect righting maneuver "+name)


def states_match(states):
    check(set(states) == {n for n, _, _ in STEPS}, "samples")
    check(states["index"]["page"] == "contents", "contents")
    check(states["article"] == states["back"] and states["article"]["page"] == "twins", "wiki")
    check(states["harbour"] == states["needle"], "retained path")
    for i in range(3):
        inspect(states[f"port{i}"], OUTWARD[:i+1])
    inspect(states["needle"], OUTWARD)
    target = states["needle"]["angle"]
    check(states["pilot"]["page"] == "Help", "help")
    check(states["step0"] == states["craft"], "closed help")
    last = total = 0
    for i, p in enumerate([*LINE, None]):
        s = states[f"step{i}" if p is not None else "docked"]
        check(s["page"] == "Pilot" and s["source"] and s["stage"] == -1, "transfer")
        check(s["target"] == target and s["limit"] == len(LINE), "borrowed bearing")
        check(s["path"] == LINE[:i] and s["time"] == i, "progress")
        check(s["solved"] == s["home"] == (p is None), "closed")
        x, y = last % 5, last // 5
        inertia = (4 + 3*x)/(16 - 3*x)
        check(abs(s["radius"]**2 - inertia) < 1e-9, "position")
        check(abs(s["theta"]-math.radians(total)) < 1e-9, "heading")
        check(abs(s["arm"]-math.radians(total+90-30*y)) < 1e-9, "arm")
        check(s["momentum"] == [0, 0] and s["kinetic"] == 0, "rest")
        if p is not None:
            total += (p//5-y)*30*inertia/(1+inertia)
            last = p
    check(states["logbook"]["page"] == "Replay" and not states["logbook"]["playing"]
          and states["logbook"]["time"] == len(LINE), "playback")
    check(states["return"] == states["docked"], "no rewind on exit")
    check(states["docked"]["area"] == 7 and abs(total-target) < 0.4, "docked")
    print("Angles", target, total, "error", abs(target-total))


case = MeasuredRoute(START, STEPS, states_match, "righting.json", "INFINITY_GUIDE_TEST", 106)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
