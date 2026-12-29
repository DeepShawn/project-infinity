"""Two star plates and a physical flight in a portrait X11 window."""
import math
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "rooms"), ("atlas", "atlas", "parallax")]
STEPS = [
    ("gap", "explore", "glass-begin"),
    ("first", "explore", "glass-view"),
    ("plaza", "explore", "glass-view"),
    ("chart", "explore", "glass-shoot"),
    ("second", "explore", "seventh-night"),
    ("seventh", "explore", "glass-shoot"),
    ("focus", "explore", "mark-36"),
    ("near", "explore", "glass-minus"),
    ("aligned", "explore", "glass-shoot"),
    ("fixed", "explore", "glass-sail"),
    ("arrived", "explore", "glass-explore"),
]


def states_match(states):
    for name, _, _ in STEPS:
        s = states[name]
        g = s["glass"]
        if (g["city"], g["dates"], g["target"], g["site"], g["replayed"]) != ("奇恒", [1144, 1149], "霁舟", 0, False):
            raise ValueError("Wrong survey or an imported solution")
        if not g["stopped"] or g["view"] != (name == "plaza"):
            raise ValueError("The street was not stationary")
        if name != "arrived" and (s["stage"] != "大地" or not s["feet"] or not s["solid"]):
            raise ValueError("Need both observations on the ground")
        if name == "gap":
            if (g["phase"], g["landmark"]) != ("gap", "石碑"):
                raise ValueError("The lost instrument was still present")
        elif name in ["first", "plaza", "chart"]:
            if g["phase"] != "first" or g["landmark"] != "星仪" or not 11440 <= s["years"] < 11450:
                raise ValueError("First plate not before the interval")
            if not g["ready"] or g["nights"] != [0, 0] or g["alt"] < 8:
                raise ValueError("Morning or obstructed target")
        elif name in ["second", "seventh"]:
            i = 6 if name == "seventh" else 0
            if (g["phase"], g["landmark"], g["ready"], g["nights"]) != ("second", "星仪", i == 6, [0, i]):
                raise ValueError("Second plate must rise before the shutter can open")
            if not 11490 <= s["years"] < 11500 or (g["alt"] >= 8) != (i == 6):
                raise ValueError("Incorrect date or elevation")
        else:
            d = {"focus": 60, "near": 36}.get(name, 35)
            stage = {"fixed": "fixed", "arrived": "arrived"}.get(name, "focus")
            if (g["phase"], g["dial"], g["ready"], g["nights"]) != (stage, d, d == 35, [0, 6]):
                raise ValueError("Wrong position on the focussing dial")
            if not math.isclose(g["angle"], 7.221817, abs_tol=1e-6):
                raise ValueError("The rays no longer meet at the measured angle")
    s = states["arrived"]
    if s["name"] != "霁舟" or s["body"] or not s["star"] or s["flying"] or s["lg"] < 9:
        raise ValueError("Did not reach the intended star system")


case = MeasuredRoute(ENTRY, STEPS, states_match, "parallax.json", "INFINITY_PARALLAX_TEST", 95)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
