"""Real taps on a distress call, a missed guess and the walkable destination."""
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute


ENTRY = [("home", "home", "rooms"), ("atlas", "atlas", "fix")]
STEPS = [
    ("receive", "fix", "early"),
    ("near", "fix", "call-mark"),
    ("one", "fix", "late"),
    ("later", "fix", "call-mark"),
    ("blind", "fix", "call-pick:1"),
    ("still", "fix", "call-post:0"),
    ("split", "fix", "call-pick:0"),
    ("miss", "fix", "call-pick:1"),
    ("locate", "fix", "call-land"),
    ("square", "explore", "back"),
    ("return", "fix", "call-next"),
    ("second", "fix", "back"),
]


def states_match(states):
    def check(ok, note):
        if not ok:
            raise ValueError("Fix: " + note)

    check(set(states) == {k for k, _, _ in STEPS}, "route")
    reference = states["receive"]
    check(reference["cities"] == ["奇恒", "希比港"] and reference["time"] == 0, "array")
    for name in ["receive", "near", "one", "later", "blind", "still", "split", "miss", "locate", "return"]:
        s = states[name]
        check(s["site"] == 0 and s["four"] == reference["four"] and len(s["four"]) == 4, name)
        if name not in ["locate", "return"]:
            check(s["land"] == -1, "early reveal")
    for name, target in [("near", 4.15375663), ("later", 10.36700367)]:
        s = states[name]
        check(s["aligned"] and abs(s["time"]-target) < 0.15, name)
    for name, value, mask in [("one", 4.15375663, 1), ("blind", 10.36700367, 3)]:
        s = states[name]
        check(abs(s["time"]-value) < 1e-7 and s["marked"] == mask, "tag")
        check(len(s["errors"]) == 4 and all(abs(q) < 1e-8 for q in s["errors"]), "clock")
    for name in ["blind", "still"]:
        s = states[name]
        check(s["predictions"] == [817, 817] and s["actual"] == 817 and s["post"] == 2, name)
    for name in ["split", "miss", "locate"]:
        s = states[name]
        check(s["predictions"] == [761, 893] and s["actual"] == 893 and s["post"] == 0, name)
    check("换一座" in states["still"]["note"] and "不同" in states["miss"]["note"], "feedback")
    solved = states["locate"]
    check(solved["land"] == 1 and solved == states["return"], "resume")
    target = states["square"]
    town = target["folk"]["local"]
    check(target["feet"] and int(target["years"]) == target["folk"]["year"] == 11470
          and target["folk"]["signs"] == 0, "date")
    check(town["i"] == 16 and town["here"] and town["homes"] > 0, "town")
    s = states["second"]
    check(s["cities"] == ["索娅", "洁恩"] and s["marked"] == 0 and s["site"] == 1, "next")


case = MeasuredRoute(ENTRY, STEPS, states_match, "fix.json", "INFINITY_FIX_TEST", 90)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
