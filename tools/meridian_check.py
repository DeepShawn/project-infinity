"""Solve the seventh star and its dithered exposure through a Linux window."""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from dataclasses import replace

if __package__:
    from .window_check import Window, command, healthy
    from .tide_check import verify_images
    from .ios_check import screen
else:
    from window_check import Window, command, healthy
    from tide_check import verify_images
    from ios_check import screen

ENTRY = [("home", "home", "braid"), ("choice", "braid", "seventh")]
ROUTE = [
    ("ship", "meridian", "star-print"),
    ("coast", "ripple", "wave-phase"),
    ("quiet", "ripple", "wave-print"),
    ("first", "ripple", "wave-back"),
    ("twin", "meridian", "star-focus"),
    ("illusion", "meridian", "star-post:4"),
    ("bank", "sonar", "ear-pick:0"),
    ("one", "sonar", "ear-pick:2"),
    ("unique", "sonar", "ear-save"),
    ("second", "sonar", "ear-back"),
    ("excluded", "meridian", "star-focus"),
    ("aligned", "meridian", "star-print"),
    ("found", "meridian", "star-dither"),
    ("start", "meridian", "plate-shift:2"),
    ("square", "meridian", "plate-shift:4"),
    ("half", "meridian", "plate-shift:11"),
    ("third", "meridian", "plate-shift:13"),
    ("sharp", "meridian", "plate-develop"),
    ("choose", "meridian", "plate-depth"),
    ("matched", "meridian", "plate-save"),
    ("saved", "meridian", "plate-save"),
    ("returned", "meridian", "star-dither"),
    ("again", "meridian", "plate-save"),
]
POINTS = {"coast": 12/23, "twin": 54/84, "excluded": 48/84}


def require(ok, name):
    if not ok:
        raise ValueError(f"Observation failed at {name}")


def observation(line, view):
    prefix = f"PROBE parallax {view} "
    if prefix not in line:
        return None
    state = json.loads(line.split(prefix, 1)[1])
    if view == "meridian":
        # Returning from a station reloads one survey per frame. The slider
        # can already be visible while the other stations are still loading.
        require(isinstance(state.get("ready"), bool), "meridian readiness")
        if not state["ready"]:
            return None
    return state


def candidate(film):
    indices = [j for j, row in enumerate(film["lights"]) if row == [1, 1, 1]]
    require(len(indices) == 1 and len(film["lights"]) == len(film["choices"]) == 7, "triangulation")
    return indices[0]


def largest_gap(indices):
    # Integer pixel edges repeat every four detector steps. A sub-pixel
    # phase cuts a gap, including the one crossing the pixel boundary.
    cuts = sorted(set(indices))
    return 2 * max(b - a for a, b in zip(cuts, cuts[1:] + [cuts[0] + 4], strict=True))


def check_states(s):
    route = [name for name, view, _ in ROUTE if view == "meridian"]
    require(set(s) == {name for name, _, _ in ROUTE}, "all observations")
    for i, name in enumerate(route):
        row = s[name]
        n = 0 if name == "ship" else 1 if name in ("twin", "illusion") else 2
        committed = i >= route.index("found")
        final = i >= route.index("saved")
        focus = 0 if i < 2 else 54 if name in ("illusion", "excluded") else 48
        require(row["ready"] and row["possible"] == (7, 2, 1)[n] and row["sites"] == n
                and row["eyes"] == [int(n > 0), 0, 0, 0, 17 if n == 2 else 0, 0]
                and row["progress"] == [int(n > 0), 0, 0, 0, int(n == 2), 0], name + " stations")
        require(row["focus"] == focus and abs(row["au"] - 1024 / (16 + focus)) < 1e-12
                and row["lights"] == {0: 0, 54: 2, 48: 3}[focus]
                and row["confirmed"] is committed and row["saved"] == (48 if committed else -1)
                and row["second"] == (54 if final else -1), name + " distance")
        require((row["develop"] is not None) == (i > route.index("found") and name != "returned"),
                name + " room")

    photo = s["start"]["develop"]
    blank = dict(taps=0, count=0, error=-1, span=[0, 0], clear=False, chosen=-1,
                 choices=[], lights=[], saved=False, notes=False, miss=False)
    require(photo == blank, "empty plate")
    taps = [2, 4, 11, 13]
    for i, key in enumerate(("square", "half", "third", "sharp"), 1):
        offsets = taps[:i]
        span = [largest_gap(x % 4 for x in offsets), largest_gap(x // 4 for x in offsets)]
        error = math.hypot(*span) / 16
        frame = s[key]["develop"]
        require(abs(error - frame["error"]) < 1e-12 and frame == dict(
            blank, taps=sum(1 << t for t in offsets), count=i, span=span, clear=error < .18,
            error=frame["error"]), key)
    require(span == [2, 2], "quarter-pixel")

    # This route uses seed 8 with posts 0 and 4 at their first epochs.
    # Both posts see the axial emitter. Each also sees one of the six
    # foreground alignments in the ship frame, at a different focus.
    focus = [6 + 6 * ((8 + slot) % 13) for slot in range(7)]
    choices = sorted(focus)
    lights = [[1, int(k in (focus[0], focus[1])), int(k in (focus[0], focus[5]))] for k in choices]
    for key in ("choose", "matched", "saved", "again"):
        photo = s[key]["develop"]
        require(photo == dict(frame, choices=choices, lights=lights,
                              chosen=choices[0] if key == "choose" else focus[0],
                              saved=key in ("saved", "again")), key + " exposure")
        require(choices[candidate(photo)] == 54, key + " unique distance")
    print("Two distances", s["found"]["au"], 1024 / (16 + s["returned"]["second"]), "error", error)


def complete(out):
    report = json.loads((out / "stars.json").read_bytes())
    log = (out / "log.txt").read_text()
    healthy(log, report["pid"], report["pid"])
    states = report["states"]
    check_states(states)
    route = ENTRY + [(name, view, control + (f":{candidate(states[name]['develop'])}" if name == "choose" else ""))
                     for name, view, control in ROUTE]
    require([(t["name"], t["screen"], t["control"]) for t in report["steps"]] == route, "route")
    cursor = 0
    for name, view, _ in ROUTE:
        prefix = f"PROBE parallax {view} "
        while True:
            cursor = log.index(prefix, cursor) + len(prefix)
            if json.loads(log[cursor:].splitlines()[0]) == states[name]:
                break
    for step in report["steps"]:
        require(screen((out/(step["name"]+".png")).read_bytes()) == (step["width"], step["height"]), step["name"])
    verify_images(out, report, log)
    return report


def observe(executable, folder):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, INFINITY_MERIDIAN_TEST="1")
        app = subprocess.Popen([executable, "--window", "82", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit(*ENTRY[0], wide=False))
            w.tap(w.hit(*ENTRY[1]))
            states = {}
            for name, view, control in ROUTE:
                state = w.wait(name, lambda line: observation(line, view))
                states[name] = state
                if name == "choose":
                    control += f":{candidate(state['develop'])}"
                frac = POINTS.get(name)
                if frac is not None:
                    area = re.compile(r"PROBE area " + control + r" (\d+) (\d+) (\d+) (\d+)")
                    bounds = w.wait("bounds", lambda line: tuple(map(int, m.groups())) if (m := area.search(line)) else None)
                point = w.hit(name, view, control)
                if frac is not None:
                    point = replace(point, x=round(bounds[0]+bounds[2]*frac))
                w.tap(point)
            check_states(states)
            if app.wait(timeout=105) != 0 or not (out/"window.png").is_file():
                raise RuntimeError("Missing final frame")
            report = dict(pid=w.pid, steps=w.steps, states=states)
            (out/"stars.json").write_text(json.dumps(report, indent=2)+"\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
