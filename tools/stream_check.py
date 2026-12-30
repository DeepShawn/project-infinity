"""Resolve the two currents using only the visible counters and real X11 taps."""
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute


def choice(state):
    a, b = state["counts"]
    if a == b == 6:
        return "flow-together"
    if min(a, b) < 6 < max(a, b):
        return "flow-apart"
    return "flow-next"


def sequence(states):
    yield "empty", "infall", "flow-apart"
    yield "hint", "infall", "flow-next"
    for i in range(1, 25):
        name = f"stream-{i}"
        yield name, "infall", "count"
        if choice(states[name]) != "flow-next":
            break
    else:
        raise ValueError("No witnessed intersection or separation")
    yield "record", "infall", "flow-next"
    yield "later", "infall", "flow-then"
    yield "again", "infall", "back"


def valid(states):
    def check(ok, reason):
        if not ok:
            raise ValueError("Stream measurement: "+reason)

    steps = list(sequence(states))
    check(set(states) == {name for name, _, _ in steps}, "truncated or extra observation")
    start = states["empty"]
    check(start["tick"] == 0 and start["counts"] == [0, 0] and not start["note"]
          and start["result"] == 0, "unobserved")
    hint = states["hint"]
    check(hint["note"] and hint == dict(start, note=hint["note"]), "early guess")
    previous = start
    for name, _, tag in steps:
        current = states[name]
        check(all(current[k] == start[k] for k in ("area", "axis", "zoom", "knot", "surface")),
              "changed observation")
        if tag == "count":
            check(previous["tick"] < current["tick"] <= 1000, "forward")
            check(not current["note"] and current["result"] == 0, "premature success")
            check(all(0 <= a <= b <= 12 for a, b in zip(previous["counts"], current["counts"]))
                  and current["counts"] != previous["counts"], "neither crossed")
            previous = current
    result = {"flow-together": 1, "flow-apart": 2}[choice(previous)]
    saved = dict(previous, held=previous["tick"], result=result)
    check(states["record"] == saved, "wrong proof")
    later = states["later"]
    check(later["tick"] > saved["tick"] and later["counts"] != saved["counts"]
          and later["held"] == saved["tick"] and later["result"] == result, "lost proof")
    check(states["again"] == saved, "failed to recover the same evidence")


class Streams(MeasuredRoute):
    def path(self, states):
        yield from sequence(states)

    def target(self, tag, state):
        return choice(state) if tag == "count" else tag


case = Streams([("home", "home", "prism-find"), ("landing", "home", "prism-flow")],
               [], valid, "stream.json", "INFINITY_STREAM_TEST", 100)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
