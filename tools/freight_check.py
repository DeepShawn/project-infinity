"""Carry a seal on foot using held X11 input, not a teleport or a replay."""
import sys

if __package__:
    from .route_check import MeasuredRoute
    from .fix_check import ENTRY
else:
    from route_check import MeasuredRoute
    from fix_check import ENTRY


STEPS = [
    ("receive", "fix", "early"),
    ("near", "fix", "call-mark"),
    ("one", "fix", "late"),
    ("later", "fix", "call-mark"),
    ("blind", "fix", "call-post:0"),
    ("split", "fix", "call-pick:1"),
    ("locate", "fix", "call-bridge"),
    ("street", "chamber", "seal-pick"),
    ("lift", "chamber", "seal-walk"),
    ("scale", "chamber", "drop"),
    ("receipt", "chamber", "seal-walk"),
    ("finish", "chamber", "next"),
    ("return", "fix", "back"),
]


def states_match(states):
    def check(ok, name):
        if not ok:
            raise ValueError("Foldway: " + name)

    check(set(states) == {k for k, _, _ in STEPS}, "route")
    check(states["receive"]["cities"] == ["奇恒", "希比港"], "cities")
    check([states[k]["marked"] for k in ("receive", "one", "blind")] == [0, 1, 3], "double root")
    check(states["split"]["predictions"] == [761, 893] and states["split"]["actual"] == 893,
          "a different arrival")
    r = states["locate"]
    check(r["land"] == 1 and not r["delivered"], "origin")
    check(states["return"] == dict(r, delivered=True), "same district and receiver")
    for key in ("street", "lift", "scale", "receipt", "finish"):
        m = states[key]
        night = key not in ("street", "lift")
        check(m["street"] == m["cargo"] == int(night) and m["limit"] == 18, key+" location")
        check(m["held"] == (key in ("lift", "scale")), key+" grip")
        check(m["brake"] == m["overPan"] == (key == "scale"), key+" stop")
        check(m["weighed"] == (key in ("receipt", "finish")), key+" weight")
        check(m["done"] == (key == "finish"), key+" end")
        size = 1.25 if night else 1.
        check(m["scale"] == size and m["mass"] == 12 * size**3, key+" density")


case = MeasuredRoute(ENTRY, STEPS, states_match, "foldway.json", "INFINITY_FREIGHT_TEST", 104,
                     until_next=frozenset({"lift", "receipt"}))
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
