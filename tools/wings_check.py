"""Compare two futures in the practice sandbox, then leave without committing."""
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "table"), ("drawer", "sandbox", "butterfly")]
STEPS = [
    ("first", "sandbox", "flutter-time"),
    ("middle", "sandbox", "flutter-first"),
    ("return", "sandbox", "flutter-w"),
    ("fourth", "sandbox", "flutter-zero"),
    ("zero", "sandbox", "flutter-step:1"),
    ("tiny", "sandbox", "flutter-star:0"),
    ("swapped", "sandbox", "flutter-back"),
]


def states_match(states):
    def check(ok, why):
        if not ok:
            raise ValueError("Flutter: " + why)

    check(set(states) == {s[0] for s in STEPS}, "route")
    a = states["first"]
    check(a["power"] == a["best"] == 300 and a["apart"] >= 1., "first")
    check(a["trio"] == [3, 1, 2] and a["sample"] == a["first"] == 209, "witness")
    check(abs(a["elapsed"]-209*0.28/30) < 1e-11, "clock")
    check(a == states["return"] and not a["fourth"], "cursor")
    check(states["fourth"] == dict(a, fourth=True), "projection changed distance")
    check(178 <= states["middle"]["sample"] <= 182, "midpoint")
    b = states["zero"]
    check(b["power"] == b["apart"] == 0 and b["first"] == -1, "null")
    c = states["tiny"]
    check(c["power"] == 1 and 0 < c["apart"] < 0.01, "one detent")
    check(states["swapped"]["trio"] == [1, 3, 2], "new witness")
    for k, s in states.items():
        check(s["flutter"] and s["practice"] and s["tick"] == 0, k)
        check(s["count"] == 361 and s["stop"] == "complete", k)
        check(s["source"] == a["source"] and s["hash"] == a["hash"] and s["lines"] == 1, k)


case = MeasuredRoute(ENTRY, STEPS, states_match, "flutter.json", "INFINITY_WINGS_TEST", 74)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
