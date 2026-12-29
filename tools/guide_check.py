"""Use X11 to read a hint, open a spoiler and play the card from its article."""
import sys
if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "wiki")]
READ = [
    ("contents", "first", "contents", 0),
    ("start", "item:5", "triangle", 1),
    ("clue", "back", "hint", 2),
    ("again", "item:6", "triangle", 1),
    ("solution", "contents", "answer", 2),
    ("reset", "item:1", "contents", 0),
    ("atlas", "item:2", "atlas", 1),
    ("letter", "item:2", "mail", 2),
]
BACK = [
    ("resume", "back", "mail", 2),
    ("chapter", "contents", "atlas", 1),
    ("time", "item:2", "contents", 0),
    ("camera", "item:1", "time", 1),
    ("lens", "next", "camera", 2),
    ("later", "prev", "camera", 2),
    ("earlier", "pin", "camera", 2),
    ("pinned", "contents", "camera", 2),
    ("goto", "mark", "contents", 0),
    ("reading", "pin", "camera", 1),
    ("clear", "exit", "camera", 1),
]
route = [(k, "guide", "wiki-"+a) for k, a, *_ in READ] + [("guest", "armillary", "orbit-back")]
route.extend((k, "guide", "wiki-"+a) for k, a, *_ in BACK)


def states_match(states):
    for name, _, key, depth in READ + BACK:
        s = states[name]
        if (s["page"], s["depth"], s["failed"]) != (key, depth, False):
            raise ValueError(f"Incorrect reader path in {name}")
        if s["marked"] is not (name in ("pinned", "reading")):
            raise ValueError(f"Incorrect bookmark in {name}")
        if s["sheet"] != (2 if name == "later" else 1) or s["sheet"] > s["pages"]:
            raise ValueError(f"Incorrect page turn in {name}")
    if states["earlier"] != states["lens"] or states["letter"] != states["resume"]:
        raise ValueError("Reader lost its position")
    guest = states["guest"]
    if guest["lost"] != 3 or not all(guest[k] is True for k in ("mail", "guest", "test")):
        raise ValueError("Missing actual guest puzzle")


case = MeasuredRoute(ENTRY, route, states_match, "guide.json", "INFINITY_GUIDE_TEST", 75)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
