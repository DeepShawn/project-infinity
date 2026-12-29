"""Observe one causal measurement through a real, empty Linux window."""
import re
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "braid"), ("choice", "braid", "dark-star")]
ROUTE = [
    ("start", "stage:2"), ("fourth", "step:0"), ("west", "step:0"),
    ("base", "step:3"), ("one", "step:3"), ("two", "step:3"), ("three", "step:3"),
    ("flat", "push:0"), ("along-y", "push:1"), ("weak", "aim:2"),
    ("free", "push:1"), ("strong", "read"), ("measure", "flip"),
    ("solved", "enter"), ("universe", "back"), ("returned", "flip"),
    ("other", "recall"), ("remember", "back"), ("confirmed", "back"),
]
ROUTE = [(name, "sandbox", "back") if name == "universe" else (name, "dark-star", "dark-"+control)
         for name, control in ROUTE]


def require(ok, why):
    if not ok:
        raise ValueError("Dark star: " + why)


def states_match(states):
    require(set(states) == {name for name, _, _ in ROUTE}, "unexpected steps")

    def check(name, **want):
        for key, value in want.items():
            require(states[name][key] == value, f"{name}.{key}")

    check("start", stage=0, stars=0, miss=42, x=0, z=0, helper=False)
    # The manually chosen second westward step has the same rounded
    # curvature score. Its detector residual is a different integer.
    for name, x, z, miss, pixels in [
        ("fourth", 0, 0, 78, 77), ("west", -1, 0, 72, 76), ("base", -2, 0, 72, 77),
        ("one", -2, 1, 55, 66), ("two", -2, 2, 36, 51), ("three", -2, 3, 20, 30),
        ("flat", -2, 4, 0, 0),
    ]:
        check(name, stage=2, x=x, z=z, mass=2, stars=0, instrument=0,
              state="Ambiguous" if z == 4 else "Track", side=1, helper=False,
              miss=miss, passive=pixels, pixels=pixels)
    check("flat", passive=0, miss=0, mirrorPixels=0)
    check("along-y", aim=0, instrument=2, state="Ambiguous", mirrorPixels=0)
    check("weak", aim=0, instrument=5, state="Ambiguous", mirrorPixels=1, stars=0)
    check("free", aim=2, instrument=0, state="Ambiguous", mirrorPixels=0)
    for name in ["strong", "measure", "other"]:
        check(name, aim=2, instrument=7, side=1, passive=0, state="OtherSide",
              signal=[5, 2, 1, 990, 947, 990], mirrorPixels=43, pixels=43,
              stars=int(name == "other"), inspect=name != "strong")
    for name in ["solved", "returned", "remember", "confirmed"]:
        check(name, aim=2, instrument=7, side=-1, passive=0, state="Resolved",
              signal=[5, 2, 1, 990, 990, 947], mirrorPixels=43, pixels=0,
              stars=1, inspect=name != "confirmed")
    require(states["returned"] == states["solved"] == states["remember"], "lost evidence")
    check("universe", tick=61, selected=False)
    require(re.fullmatch(r"[0-9a-f]{16}", states["universe"]["hash"]), "missing universe")
    print("Detector", states["solved"]["signal"], "universe", states["universe"]["hash"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "balance.json", "INFINITY_BALANCE_TEST", 72)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
