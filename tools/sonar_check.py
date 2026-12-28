"""Locate an unknown sound in the real Linux window. Only OS taps and
the clocks visible to the player are used. No seed, RNG, or target index."""
import itertools
import json
import math

if __package__:
    from .ios_check import screen
    from .tide_check import verify_images
    from .window_check import healthy
else:
    from ios_check import screen
    from tide_check import verify_images
    from window_check import healthy

PREFIX = "PROBE listening "


def signature(site):
    record = [0]*8
    for axis in range(4):
        d = math.sqrt(sum((x - 4*(axis == j))**2 for j, x in enumerate(site)))
        record[2*axis] = round(d*4000/343)
    return record


def path(signal):
    # Four positive receivers. Reverse the measurements without using the
    # player's lattice classification. The starting point is the origin.
    sites = list(itertools.product((-1, 0, 1), repeat=4))
    possible = [p for p in sites if signature(p) == signal]
    if len(possible) != 1:
        raise ValueError("Non-unique or impossible source")
    p = [0]*4
    count = sum(signature(s)[6] == signal[6] for s in sites)
    for i, target in enumerate(possible[0]):
        while p[i] != target:
            yield f"ear-axis:{i}", p.copy(), count
            p[i] = -1 if p[i] == 1 else p[i] + 1
    yield "ear-sound:1", p, count


def validate(states):
    def match(name, **expected):
        s = states[name]
        if any(s[k] != v for k, v in expected.items()):
            raise ValueError("Unexpected reading at " + name)
        return s

    route = [("array", "sonar"), ("plane", "ear-stage:1")]
    match("plane", stage=0, book=0, mask=0, hunt=None)
    for axis, mask, groups in [(0, 0, 1), (2, 1, 12), (4, 5, 27), (6, 21, 54)]:
        name = "place-" + str(axis)
        route.append((name, "ear-pick:" + str(axis)))
        match(name, stage=1, count=axis//2, mask=mask, unique=False, hunt=None, groups=groups)
    route.extend([("connected", "ear-save"), ("marked", "ear-hunt"), ("signal", "ear-light:6")])
    match("connected", mask=85, stage=1, marked=False, groups=81, book=0, unique=True)
    match("marked", mask=85, stage=1, marked=True, groups=81, book=1, hunt=None)
    start = match("signal", playing=0, sites=[[0]*4])
    if start["hunt"] != dict(round=1, attempts=0, verdict=-1, filter=-1, lit=81):
        raise ValueError("Incorrect initial hunt")
    signal = start["time"][0]
    if start["time"][1] != signature([0]*4):
        raise ValueError("Wrong initial guess")
    for j, (control, p, count) in enumerate(path(signal)):
        name = f"move-{j}"
        route.append((name, control))
        match(name, mask=85, sites=[p], time=[signal, signature(p)],
              hunt=dict(round=1, attempts=0, verdict=-1, filter=6, lit=count))
    match("replay", playing=1, sites=[p], time=[signal]*2)
    match("located", time=[signal]*2, sites=[p], book=1,
          hunt=dict(round=1, attempts=1, verdict=1, filter=6, lit=count))
    second = match("another", sites=[p], playing=0, book=1,
                   hunt=dict(round=2, attempts=0, verdict=-1, filter=-1, lit=81))
    if second["time"][0] == signal or second["time"][1] != signal:
        raise ValueError("Repeated signal or moved cursor")
    list(path(second["time"][0]))
    match("leave", stage=1, mask=85, unique=True, book=1, marked=True, hunt=None)
    route.extend([("replay", "ear-check"), ("located", "ear-check"), ("another", "ear-leave"),
                  ("leave", "ear-back"), ("instrument", "knock-back")])
    if set(states) != {key for key, _ in route[1:-1]}:
        raise ValueError("Unexpected state sequence")
    return route


def complete(out):
    record = json.loads((out / "sonar.json").read_text())
    log = (out / "log.txt").read_text()
    healthy(log, record["pid"], record["pid"])
    route = validate(record["states"])
    if [(s["name"], s["control"]) for s in record["steps"]] != route:
        raise ValueError("Unexpected sequence of locations")
    actual = [json.loads(line.split(PREFIX, 1)[1]) for line in log.splitlines() if PREFIX in line]
    cursor = 0
    for name, _ in route[1:-1]:
        cursor = actual.index(record["states"][name], cursor) + 1
    for s in record["steps"]:
        if screen((out / (s["name"]+".png")).read_bytes()) != (s["width"],s["height"]):
            raise ValueError("Incorrect window size")
    verify_images(out, record, log)
    return record


def observe(window):
    states = {}

    def step(label, control):
        states[label] = window.wait(label, lambda line: json.loads(line.split(PREFIX, 1)[1]) if PREFIX in line else None)
        window.tap(window.hit(label, "sonar", control))

    start = len(window.steps)
    window.tap(window.hit("array", "chamber", "sonar"))
    step("plane", "ear-stage:1")
    for axis in [0, 2, 4, 6]:
        step(f"place-{axis}", f"ear-pick:{axis}")
    step("connected", "ear-save")
    step("marked", "ear-hunt")
    step("signal", "ear-light:6")
    for j, (control, _, _) in enumerate(path(states["signal"]["time"][0])):
        step(f"move-{j}", control)
    step("replay", "ear-check")
    step("located", "ear-check")
    step("another", "ear-leave")
    step("leave", "ear-back")
    window.hit("instrument", "chamber", "knock-back")
    validate(states)
    report = dict(steps=window.steps[start:], states=states, pid=window.pid)
    (window.out / "sonar.json").write_text(json.dumps(report,indent=2)+"\n")
