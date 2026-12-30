"""Carry the letter from a real receipt, miss once and fix the gate by hand."""
import json
from pathlib import Path
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute


ENTRY = [("home", "home", "rooms"), ("atlas", "atlas", "fix")]
STEPS = [
    ("desk", "fix", "call-mail"),
    ("choose", "fix", "call-wind"),
    ("start", "windpost", "wind-head"),
    ("other", "windpost", "wind-head"),
    ("paper", "windpost", "wind-send"),
    ("cross", "windpost", "wind-invert"),
    ("error", "windpost", "wind-retry"),
    ("once", "windpost", "wind-right"),
    ("lined", "windpost", "wind-invert"),
    ("reply", "windpost", "wind-reset"),
    ("recover", "windpost", "back"),
    ("menu", "fix", "back"),
    ("desk-again", "fix", "back"),
]


def measured():
    path = Path(__file__).resolve().parents[1] / "docs/benchmark/windpost-0.48.0/echoes.json"
    return json.loads(path.read_bytes())["towns"][:2]


def letters(s):
    def need(ok, name):
        if not ok:
            raise ValueError("Wind: " + name)
    names = ["start", "other", "paper", "cross", "error", "once", "lined", "reply", "recover"]
    a, b, c, gate, lost, retry, aligned, end, new = (s[k] for k in names)
    first, second = measured()
    for k, state in enumerate((a, b, c, gate, lost, retry, aligned, end, new)):
        city = second if k == 1 else first
        need((state["city"], state["walls"], state["year"], state["homes"]) ==
             (city["city"], city["walls"], city["years"], city["homes"]), names[k] + " wrong city")
        need(state["ink"] == city["particles"] == 1026 and not state["paused"], "mass or pause")
        need(state["solved"] == (k == 7), "unearned seal")
        if k in (0, 1, 2, 8):
            need(state["phase"] == "Draw" and state["time"] == state["trials"] == 0
                 and state["town"] == state["shift"] == 0 and state["hit"] == 1026
                 and state["north"] == state["south"] == [0]*8, "fresh letter")
        else:
            need(state["north"] == first["north"] and state["south"] == first["south"], "gate readings")
            move = state["shift"]
            cells = state["south"]
            need(state["aligned"] == cells[move:] + cells[:move], "false rotation")
            expected = sum(i == j for i, j in zip(state["aligned"], state["north"]))
            need(state["matches"] == expected, "shown matches")
    need(a == c == new and a["state"] == b["state"] and a["side"] == 0 and b["side"] == 1, "rewrite")
    need(gate["phase"] == "Lock" and gate["time"] == 120 and gate["trials"] == gate["shift"] == 0
         and gate["town"] > 0 and gate["matches"] < 8, "premature turn")
    need(lost["phase"] == "Result" and lost["time"] == 0 and lost["trials"] == 1
         and lost["hit"] == first["particles"] - first["lost"] and lost["state"] != gate["state"],
         "wrong return")
    need(retry == dict(gate, trials=1), "intermediate state lost")
    need(aligned == dict(retry, matches=8, shift=first["gate"], aligned=first["north"]), "alignment")
    need(end["trials"] == 2 and end["phase"] == "Result" and end["shift"] == first["gate"]
         and end["time"] == end["town"] == 0 and end["hit"] == first["restored"], "final stroke")


def valid(s):
    if (set(s) != {k for k, _, _ in STEPS} or s["desk"]["panel"] != "Desk"
            or s["desk"] != s["desk-again"] or s["choose"] != s["menu"]
            or s["menu"]["panel"] != "Mail"):
        raise ValueError("Incomplete route or original dial changed")
    letters(s)


case = MeasuredRoute(ENTRY, STEPS, valid, "wind.json", "INFINITY_FIX_TEST", 88)
observe = case.observe
complete = case.complete

if __name__ == "__main__":
    observe(*sys.argv[1:])
