"""Read inside a practice card while its own chapter is open underneath."""
import sys

if __package__:
    from .route_check import MeasuredRoute
    from .twins_check import ENTRY, inspect
else:
    from route_check import MeasuredRoute
    from twins_check import ENTRY, inspect


ROUTE = [
    ("reader", "guide", "wiki-practice"),
    ("card", "guide", "wiki-item:1"),
    ("launch", "twins", "twin-port:1"),
    ("one", "twins", "twin-port:11"),
    ("question", "twins", "twin-back"),
    ("chapter", "guide", "wiki-pin"),
    ("pinned", "guide", "wiki-exit"),
    ("unchanged", "twins", "twin-port:0"),
    ("loop", "twins", "twin-back"),
    ("again", "guide", "wiki-back"),
    ("returned", "twins", "twin-back"),
    ("owner", "guide", "wiki-exit"),
]


def states_match(states):
    def require(ok, why):
        if not ok:
            raise ValueError("Field guide: " + why)

    require(set(states) == {k for k, _, _ in ROUTE}, "route")
    require(states["reader"]["page"] == "contents", "entry")
    original = states["card"]
    require(original["page"] == "twins" and original["depth"] == 1, "parent")
    for name, expected in [
        ("launch", [0]), ("one", [0, 1]), ("question", [0, 1, 11]), ("loop", [0, 1, 11, 0]),
    ]:
        inspect(states[name], expected)
    for left, right in [("question", "unchanged"), ("loop", "returned")]:
        require(states[left] == states[right], "changed " + left)
    chapter = states["chapter"]
    require(chapter["page"] == "twins" and chapter["depth"] == 0 and not chapter["marked"], "wrong direct jump")
    require(dict(chapter, marked=True) == states["pinned"] == states["again"], "lost bookmark")
    require(dict(original, marked=True) == states["owner"], "parent did not see the new pin")


case = MeasuredRoute(ENTRY, ROUTE, states_match, "field.json", "INFINITY_GUIDE_TEST", 72,
                     hold=frozenset({"question", "loop"}))
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
