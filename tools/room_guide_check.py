"""Pause in a real chamber, read its hint and solution, bookmark and resume."""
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
READ = [
    ("book", "item:1", "room-wake", 0),
    ("hint", "back", "hint", 1),
    ("again", "item:2", "room-wake", 0),
    ("full", "back", "answer", 1),
    ("save", "pin", "room-wake", 0),
    ("marked", "back", "room-wake", 0),
]
MORE = [
    ("saved", "pin", "room-wake", 0),
    ("clear", "exit", "room-wake", 0),
]
steps = [("paused", "chamber", "room-wiki")]
steps.extend((k, "guide", "wiki-"+button) for k, button, *_ in READ)
steps.append(("returned", "chamber", "room-wiki"))
steps.extend((k, "guide", "wiki-"+button) for k, button, *_ in MORE)
steps.append(("unchanged", "chamber", "m0"))


def states_match(states):
    first = states["paused"]
    if (first["level"], first["paused"], first["outside"]) != ("醒来", True, False) or first["tick"] <= 0:
        raise ValueError("Expected an active first chamber paused after entry")
    if states["returned"] != first or states["unchanged"] != first:
        raise ValueError("Reading or pinning changed the suspended simulation")
    for step, _, key, depth in READ + MORE:
        s = states[step]
        if (s["page"], s["depth"], s["failed"], s["sheet"]) != (key, depth, False, 1):
            raise ValueError(f"Wrong article, hint or answer in {step}")
        if s["marked"] is not (step in ("marked", "saved")):
            raise ValueError(f"Bookmark not preserved in {step}")


case = MeasuredRoute(ENTRY, steps, states_match, "room-guide.json", "INFINITY_ROOM_GUIDE_TEST", 55)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
