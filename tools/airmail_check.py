"""Add an overlapping drawing with a second pen in a real native window."""
import sys

if __package__:
    from .route_check import MeasuredRoute
    from .wind_check import ENTRY, measured
else:
    from route_check import MeasuredRoute
    from wind_check import ENTRY, measured

STEPS = [
    ("desk", "fix", "call-mail"),
    ("choose", "fix", "call-wind"),
    ("start", "windpost", "wind-send"),
    ("cross", "windpost", "wind-right"),
    ("found", "windpost", "wind-invert"),
    ("reply", "windpost", "wind-add"),
    ("adding", "windpost", "wind-sign"),
    ("second", "windpost", "wind-wipe"),
    ("clean", "windpost", "wind-sign"),
    ("both", "windpost", "wind-post"),
    ("envelope", "windpost", "back"),
    ("open", "windpost", "wind-send"),
    ("next", "windpost", "wind-left"),
    ("one", "windpost", "wind-left"),
    ("lined", "windpost", "wind-invert"),
    ("arrived", "windpost", "wind-head"),
    ("gold", "windpost", "wind-head"),
    ("blue", "windpost", "wind-head"),
    ("pair", "windpost", "wind-post"),
    ("post", "windpost", "back"),
    ("seen", "windpost", "back"),
    ("menu", "fix", "back"),
    ("again", "fix", "back"),
]


def require(ok, why):
    if not ok:
        raise ValueError("Two pens: "+why)


def valid(s):
    require(set(s) == {k for k, _, _ in STEPS}, "missing step")
    first, other = measured()
    require(s["desk"] == s["again"] and s["choose"] == s["menu"], "original lost")
    a, b, c, d = (s[k] for k in ("start", "reply", "adding", "second"))
    require(a["phase"] == "Draw" and a["blue"] == 0 and a["ink"] == 1026 and a["ready"], "sample")
    require(s["cross"]["north"] == first["north"] and s["found"]["matches"] == 8, "first crossing")
    require(b["solved"] and b["shift"] == first["gate"] and b["state"] == a["state"], "first reply")
    require(c["adding"] and not c["ready"] and c["phase"] == "Draw" and c["city"] == other["city"]
            and c["side"] != a["side"] and c["state"] == a["state"] and c["blue"] == 0, "change of pens")
    require(s["clean"] == c, "clear lost gold")
    require(d == s["both"] == s["open"] and d["ready"] and d["blue"] == 1026 and d["ink"] == 2052
            and d["dye"] != a["dye"] and d["state"] != a["state"], "two layers")
    require(s["envelope"] == dict(d, cover=True), "send")
    gate = s["next"]
    require(gate["phase"] == "Lock" and gate["shift"] == 0 and 0 < gate["town"] < gate["ink"]
            and gate["time"] == 120 and gate["blue"] == d["blue"] and gate["ink"] == d["ink"]
            and gate["dye"] != d["dye"] and gate["state"] != d["state"], "no second flow")
    for move, name in enumerate(("next", "one", "lined")):
        track = gate["south"]
        row = track[move:]+track[:move]
        count = sum(a == b for a, b in zip(row, gate["north"]))
        require(s[name] == dict(gate, shift=move, aligned=row, matches=count), "displayed values")
    r = s["arrived"]
    require(s["lined"]["matches"] == 8 and r["solved"] and r["phase"] == "Result" and r["view"] == 0
            and r["shift"] == other["gate"] and r["ink"] == r["hit"] == 2052
            and r["state"] == d["state"] and r["dye"] == d["dye"], "recovery")
    require(s["gold"] == dict(r, view=1) and s["blue"] == dict(r, view=2)
            and s["pair"] == r == s["seen"] and s["post"] == dict(r, cover=True), "filters")


case = MeasuredRoute(ENTRY, STEPS, valid, "airmail.json", "INFINITY_FIX_TEST", 100)
observe = case.observe
complete = case.complete

if __name__ == "__main__":
    observe(*sys.argv[1:])
