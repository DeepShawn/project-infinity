"""Read a real interval between two independently observed frame counts."""
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "set"), ("options", "settings", "rates")]
ROUTE = [
    ("zero", "rates", "pace-toggle"),
    ("start", "rates", "back"),
    ("before", "settings", "back"),
    ("rest", "home", "set"),
    ("after", "settings", "rates"),
    ("read", "rates", "pace-toggle"),
    ("paused", "rates", "pace-clear"),
    ("confirm", "rates", "pace-cancel"),
    ("kept", "rates", "pace-clear"),
    ("sure", "rates", "pace-erase"),
    ("gone", "rates", "back"),
]


def states_match(states):
    def check(ok, reason):
        if not ok:
            raise ValueError("Frame log: " + reason)

    check(set(states) == {item[0] for item in ROUTE}, "route")
    zero = states["zero"]
    check(not zero["active"] and not zero["bad"] and not zero["pictures"], "empty")
    check(states["start"] == dict(zero, active=True), "record")
    before, rest, after = (states[k]["submitted"] for k in ("before", "rest", "after"))
    check(before < rest < after, "no new frames")
    r = states["read"]
    check(r["active"] and not r["bad"] and r["seconds"] >= 2, "time")
    check(0 < r["pictures"] <= after-before, "frames")
    check(r["scene"] == "home" and r["backend"] in {"Vulkan", "Gl", "softbuffer"}, "source")
    check(0 <= r["p5"] <= r["p50"] <= r["pictures"], "distribution")
    check(0 < r["peak"] and 0 <= r["gap"] <= r["peak"] and r["slow"] <= r["pictures"], "intervals")
    check(states["paused"] == states["kept"] == dict(r, active=False), "cancel")
    check(states["confirm"] == states["sure"] == dict(r, active=False, confirm=True), "confirm")
    check(states["gone"] == zero, "not cleared")


case = MeasuredRoute(ENTRY, ROUTE, states_match, "rates.json", "INFINITY_RATES_TEST", 64)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
