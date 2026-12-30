"""Real X11 delivery, turn through W, collide between poses and finish a mould."""
import sys
from math import isclose

if __package__:
    from .route_check import MeasuredRoute
    from . import freight_check as cargo
else:
    from route_check import MeasuredRoute
    import freight_check as cargo


STEPS = cargo.STEPS[:-1] + [
    ("return", "fix", "call-seal"),
    ("stamp", "seal", "hand-turn:4"),
    ("side", "seal", "hand-undo"),
    ("reset", "seal", "hand-turn:4"),
    ("again", "seal", "hand-turn:4"),
    ("mirror", "seal", "hand-next"),
    ("bridge", "seal", "hand-turn:4"),
    ("stop", "seal", "hand-hint"),
    ("tip", "seal", "hand-turn:0"),
    ("xy", "seal", "hand-turn:4"),
    ("turn", "seal", "hand-turn:4"),
    ("twice", "seal", "hand-turn:0"),
    ("match", "seal", "hand-exit"),
    ("open", "fix", "back"),
]


def states_match(states):
    def check(ok, label):
        if not ok:
            raise ValueError("Four-dimensional stamp " + label)

    check(set(states) == {tag for tag, _, _ in STEPS}, "route")
    cargo.states_match({tag: states[tag] for tag, _, _ in cargo.STEPS})
    check(states["open"] == states["return"], "lost the original letter")
    for tag, view, _ in STEPS:
        if view != "seal":
            continue
        p = states[tag]
        check(not (p["moving"] or p["guest"] or p["edit"]), tag + " input")
        check(p["target"] == [-1, 2, 3, -4], tag + " mould")
        check(p["done"] == (tag in ("mirror", "match")), tag + " completion")
    start = states["stamp"]
    check(start == states["reset"] and start["hand"] == 1 and start["rest"] == 2, "undo")
    s = states["side"]
    check(s == states["again"] and s["hand"] == 0 and s["steps"] == 1, "replay")
    check(s["w"] == [5, -1, 1] and s["now"] == [-4, 2, 3, 1], "pass through W")
    stop = states["stop"]
    a, b, angle = stop["impact"]
    check(a == b == 0 and isclose(angle, 35.876249237, abs_tol=1e-6), "contact")
    check(stop["steps"] == 0 and stop["now"] == start["now"], "failed turn")
    check(states["tip"]["tip"] == 0, "direction")
    for j, tag in enumerate(("tip", "xy", "turn", "twice", "match")):
        p = states[tag]
        check(p["steps"] == j and p["rest"] == 4-j and p["impact"] is None, tag + " distance")
    for name, steps in (("mirror", 2), ("match", 4)):
        p = states[name]
        check(p["hand"] == -1 and p["matched"] == 3 and p["now"] == p["target"], name)
        check(p["steps"] == steps and p["site"] == steps//2-1, "minimum route")


case = MeasuredRoute(cargo.ENTRY, STEPS, states_match, "seal.json", "INFINITY_FREIGHT_TEST", 120,
                     until_next=cargo.case.until_next)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
