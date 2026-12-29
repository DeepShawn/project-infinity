"""Verify each stop in a locally solved, playable chamber from an X11 window."""
import sys
if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [
    ("home", "home", "rooms"),
    ("atlas", "atlas", "enter"),
    ("playing", "chamber", "pause"),
]
STEPS = [
    ("own", "chamber", "lesson"),
    ("pickup", "relay", "show-step"),
    ("drop", "relay", "step-back"),
    ("rewound", "relay", "step-next"),
    ("jumped", "relay", "step-back"),
    ("again", "relay", "take"),
    ("trying", "chamber", "m4"),
    ("returned", "chamber", "m0"),
]


def states_match(states):
    own = states["own"]
    if (own["level"], own["paused"], own["guest"]) != ("醒来", True, False) or own["tick"] <= 0:
        raise ValueError("Not paused inside the player's room")
    for k, t, i in [("pickup", 58, 0), ("drop", 172, 1)]:
        point = states[k]
        check = dict(lesson=True, ready=True, level=own["level"], tick=t, played=t, cue=i, until=-1,
                     held=bool(i), stops=2, running=False, seeking=False, failed=False, done=False)
        if not all(point[key] == value for key, value in check.items()):
            raise ValueError("Invalid cue or wrong side of a gesture")
    start, second = states["pickup"], states["drop"]
    if start["hash"] == second["hash"] or any(states[k] != start for k in ("rewound", "again")):
        raise ValueError("Going back did not reproduce the initial pose")
    if states["jumped"] != second:
        raise ValueError("Seek and playback disagree")
    trial = states["trying"]
    if not trial["guest"] or not trial["paused"] or trial["done"]:
        raise ValueError("The trial must start paused and independent")
    for key in ("tick", "hash", "level", "lives", "held"):
        if trial[key] != start[key]:
            raise ValueError("Handoff changed "+key)
    if states["returned"] != own:
        raise ValueError("Rehearsal must preserve the original attempt")


case = MeasuredRoute(ENTRY, STEPS, states_match, "lesson.json", "INFINITY_LESSON_TEST", 48)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
