"""Observe one causal measurement through a real, empty Linux window."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

if __package__:
    from .window_check import Window, command, healthy
    from .tide_check import verify_images
    from .ios_check import screen
else:
    from window_check import Window, command, healthy
    from tide_check import verify_images
    from ios_check import screen

ENTRY = [("home", "home", "braid"), ("choice", "braid", "dark-star")]
ROUTE = [
    ("start", "stage:2"), ("fourth", "step:0"), ("west", "step:0"),
    ("base", "step:3"), ("one", "step:3"), ("two", "step:3"), ("three", "step:3"),
    ("flat", "push:0"), ("along-y", "push:1"), ("weak", "aim:2"),
    ("free", "push:1"), ("strong", "read"), ("measure", "flip"),
    ("solved", "enter"), ("universe", "back"), ("returned", "flip"),
    ("other", "recall"), ("remember", "back"), ("confirmed", "back"),
]
ROUTE = [(name, "sandbox", "back") if name == "universe" else (name, "dark-star", "dark-"+control)
         for name, control in ROUTE]


def require(ok, why):
    if not ok:
        raise ValueError("Dark star: " + why)


def states_match(states):
    require(set(states) == {name for name, _, _ in ROUTE}, "unexpected steps")

    def check(name, **want):
        for key, value in want.items():
            require(states[name][key] == value, f"{name}.{key}")

    check("start", stage=0, stars=0, miss=42, x=0, z=0, helper=False)
    # The manually chosen second westward step has the same rounded
    # curvature score. Its detector residual is a different integer.
    for name, x, z, miss, pixels in [
        ("fourth", 0, 0, 78, 77), ("west", -1, 0, 72, 76), ("base", -2, 0, 72, 77),
        ("one", -2, 1, 55, 66), ("two", -2, 2, 36, 51), ("three", -2, 3, 20, 30),
        ("flat", -2, 4, 0, 0),
    ]:
        check(name, stage=2, x=x, z=z, mass=2, stars=0, instrument=0,
              state="Ambiguous" if z == 4 else "Track", side=1, helper=False,
              miss=miss, passive=pixels, pixels=pixels)
    check("flat", passive=0, miss=0, mirrorPixels=0)
    check("along-y", aim=0, instrument=2, state="Ambiguous", mirrorPixels=0)
    check("weak", aim=0, instrument=5, state="Ambiguous", mirrorPixels=1, stars=0)
    check("free", aim=2, instrument=0, state="Ambiguous", mirrorPixels=0)
    for name in ["strong", "measure", "other"]:
        check(name, aim=2, instrument=7, side=1, passive=0, state="OtherSide",
              signal=[5, 2, 1, 990, 947, 990], mirrorPixels=43, pixels=43,
              stars=int(name == "other"), inspect=name != "strong")
    for name in ["solved", "returned", "remember", "confirmed"]:
        check(name, aim=2, instrument=7, side=-1, passive=0, state="Resolved",
              signal=[5, 2, 1, 990, 990, 947], mirrorPixels=43, pixels=0,
              stars=1, inspect=name != "confirmed")
    require(states["returned"] == states["solved"] == states["remember"], "lost evidence")
    check("universe", tick=61, selected=False)
    require(re.fullmatch(r"[0-9a-f]{16}", states["universe"]["hash"]), "missing universe")
    print("Detector", states["solved"]["signal"], "universe", states["universe"]["hash"])


def complete(out):
    report = json.loads((out / "balance.json").read_bytes())
    log = (out / "log.txt").read_text()
    healthy(log, report["pid"], report["pid"])
    states_match(report["states"])
    require([(s["name"], s["screen"], s["control"]) for s in report["steps"]] == ENTRY + ROUTE, "route")
    cursor = 0
    for step in report["steps"]:
        name, view = step["name"], step["screen"]
        if name in report["states"]:
            prefix = f"PROBE measure {view} "
            cursor = log.index(prefix, cursor) + len(prefix)
            require(json.loads(log[cursor:].splitlines()[0]) == report["states"][name], name)
        mark = "PROBE hit {screen} {control} {x} {y} {width} {height}".format(**step)
        cursor = log.index(mark, cursor) + len(mark)
        image = (out / (name + ".png")).read_bytes()
        require(screen(image) == (step["width"], step["height"]), name)
    verify_images(out, report, log)
    return report


def observe(executable, folder):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, INFINITY_BALANCE_TEST="1")
        app = subprocess.Popen([executable, "--window", "72", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            for step in ENTRY:
                w.tap(w.hit(*step, wide=False))
            states = {}
            for name, view, control in ROUTE:
                prefix = f"PROBE measure {view} "
                states[name] = w.wait(name, lambda line: json.loads(line.split(prefix, 1)[1]) if prefix in line else None)
                w.tap(w.hit(name, view, control))
            states_match(states)
            if app.wait(timeout=98) != 0 or not (out/"window.png").is_file():
                raise RuntimeError("Missing final frame")
            report = dict(pid=w.pid, steps=w.steps, states=states)
            (out/"balance.json").write_text(json.dumps(report, indent=2)+"\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
