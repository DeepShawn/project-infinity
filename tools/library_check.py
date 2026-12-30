"""Recover an observatory using only native mouse taps and the historical town."""
import math
import sys

if __package__:
    from .parallax_check import ENTRY, STEPS as PHOTOS
    from .route_check import MeasuredRoute
else:
    from parallax_check import ENTRY, STEPS as PHOTOS
    from route_check import MeasuredRoute


STEPS = PHOTOS[:-2] + [
    ("fixed", "explore", "glass-library"),
    ("plan", "explore", "five-turns"),
    ("early", "explore", "shelf-send"),
    ("miss", "explore", "shelf-again"),
    ("revised", "explore", "shelf-more"),
    ("six", "explore", "shelf-send"),
    ("restored", "explore", "shelf-original"),
    ("stone", "explore", "shelf-original"),
    ("sent", "explore", "sixth-decade"),
    ("later", "explore", "fifth-decade"),
    ("there", "explore", "shelf-chart"),
    ("chart6", "explore", "back"),
    ("returned", "explore", "glass-sail"),
    ("arrived", "explore", "glass-explore"),
]


def states_match(states):
    def require(ok, detail):
        if not ok:
            raise ValueError(f"Incorrect library receipt {detail}")

    for name, _, _ in STEPS:
        q = states[name]
        if name == "arrived":
            require(q["name"] == "霁舟" and not q["flying"] and q["star"] and q["glass"]["phase"] == "arrived", name)
            continue
        require(q["stage"] == "大地" and q["solid"] and q["feet"], name)
        if name in ["fixed", "returned"]:
            g = q["glass"]
            require(g["replayed"] == (name == "returned") and g["phase"] == "fixed" and g["ready"], name)
            require(g["nights"] == [0, 6] and g["dial"] == 35 and g["target"] == "霁舟", name)
        if name not in ["plan", "early", "miss", "revised", "six", "restored", "stone", "sent", "later", "there", "chart6"]:
            continue
        r = q["library"]
        plan = name in ["plan", "early", "revised", "six"]
        flag = name in ["plan", "early", "miss", "revised"]
        sent = not plan and name != "stone"
        preserved = not plan and not flag
        turns = 1 if name == "plan" else 5 if flag else 6
        tick = 1149 if name == "later" else 1148
        require(r["ready"] and not r["replay"] and r["site"] == r["selected"] == 0, name)
        require(r["phase"] == ("plan" if plan else "inspect") and r["turns"] == [turns, 0], name)
        require(r["cursor"] == tick and tick * 10 <= q["years"] < (tick + 1) * 10, name)
        require(r["chart"] == (plan or name == "chart6") and r["sent"] == sent, name)
        require(r["max"] == 8 and r["plain"] == 33 and r["goal"] == 16, name)
        require(r["won"] == preserved and r["score"] == (0 if plan else 49 if preserved else 33), name)
        require(r["actual"] == (49 if sent and preserved else 33), name)
        require(r["landmark"] == ("星仪" if sent and preserved else "石碑"), name)
        require(len(r["arrivals"]) == 1, name)
        if turns == 6:
            require(math.isclose(r["arrivals"][0], 11482.732442715, abs_tol=1e-6, rel_tol=0), name)
        elif turns == 5:
            require(11475 < r["arrivals"][0] < 11476, name)
    for other in ["sent", "there"]:
        require(states[other]["library"] == states["restored"]["library"], other)
    require(states["restored"]["years"] == states["stone"]["years"], "same morning")
    require(states["early"]["library"] == states["revised"]["library"], "fresh attempt")


case = MeasuredRoute(ENTRY, STEPS, states_match, "library.json", "INFINITY_PARALLAX_TEST", 110)
observe = case.observe
complete = case.complete

if __name__ == "__main__":
    observe(*sys.argv[1:])
