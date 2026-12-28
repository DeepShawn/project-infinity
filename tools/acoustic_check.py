"""Exercise the real meter, the solo selector and the listener with the OS pointer."""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

if __package__:
    from . import sonar_check
    from .ios_check import screen as dimensions
    from .tide_check import verify_images
    from .window_check import Window, Target, command, healthy
else:
    import sonar_check
    from ios_check import screen as dimensions
    from tide_check import verify_images
    from window_check import Window, Target, command, healthy

PREFIX = "PROBE acoustic "
ROUTE = ("meter", "mix", "selected", "right", "middle", "left", "return")


def match(values, expected):
    return (len(values) == len(expected)
            and all(type(a) in (int, float) and math.isclose(a, b, abs_tol=1e-6, rel_tol=0)
                    for a, b in zip(values, expected)))


def validate(states):
    first = states["meter"]
    if (states["return"] != first or first["meter"]["ear"] is not None
            or type(first["tick"]) is not int or first["tick"] <= 0
            or not re.fullmatch("[a-f0-9]{16}", first["hash"])):
        raise ValueError("The meter did not return to the same instant")
    for pulse, (name, angle, side) in enumerate([
            ("mix", 0, 0), ("selected", 0, 0), ("right", 90, 1),
            ("middle", 0, 0), ("left", -90, -1)]):
        state = states[name]
        meter = state["meter"]
        if {**state, "meter": {**meter, "ear": None}} != first:
            raise ValueError("The instrument changed the room")
        a = meter["ear"]
        distance = [0, 8, 8, 16, 16]
        if (a["yaw"] != angle or a["pulses"] != pulse or a["solo"] != (3 if pulse else 0)
                or a["mark"] != 0 or a["guide"] or a["stretch"] != 1
                or not match(a["length"], distance)
                or not match(a["time"], [x / 343 for x in distance])
                or not match(a["image"], [0, 6, 12, 9, 36])
                or not match(a["hops"], [0, 1, 1, 2, 2])
                or not match(a["pan"], [0, -side, side, -side, side])):
            raise ValueError("Unexpected direction, geometry or sound schedule " + name)


def complete(out):
    record = json.loads((out / "ears.json").read_text())
    log = (out / "log.txt").read_text()
    if [s["name"] for s in record["steps"]] != ["home", "atlas", "opened", *ROUTE]:
        raise ValueError("Incomplete acoustic window test")
    controls = ["rooms", "room:17", "ruler", "ruler-knock", *(["knock-rows"] * 5), "ruler-knock"]
    if [s["control"] for s in record["steps"]] != controls:
        raise ValueError("Unexpected sequence of controls")
    pictures = record["steps"][5:9]
    if pictures[1]["sha256"] == pictures[3]["sha256"]:
        raise ValueError("The directions look the same")
    for step in record["steps"]:
        if dimensions((out / (step["name"] + ".png")).read_bytes()) != (step["width"], step["height"]):
            raise ValueError("Acoustic screenshot size mismatch")
    states = record["states"]
    validate(states)
    actual = [json.loads(line.split(PREFIX, 1)[1]) for line in log.splitlines() if PREFIX in line]
    cursor = 0
    for name in ROUTE:
        cursor = actual.index(states[name], cursor) + 1
    verify_images(out, record, log)
    sonar_check.complete(out)
    return record


def observe(executable, directory):
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, INFINITY_ACOUSTIC_TEST="1")
        app = subprocess.Popen([executable, "--window", "105", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit("home", "home", "rooms", wide=False))
            room = w.hit("atlas", "atlas", "room:17")
            # First tap selects a room in the atlas. A second enters it.
            command("xdotool", "mousemove", "--window", w.xid, room.x, room.y,
                    "click", "--repeat", 2, "--delay", 800, 1)
            w.tap(w.hit("opened", "chamber", "ruler"))
            states = {}

            def reading(name):
                states[name] = w.wait(name, lambda line: json.loads(line.split(PREFIX, 1)[1]) if PREFIX in line else None)
                if states[name]["meter"]["ear"] is None:
                    return w.hit(name, "chamber", "ruler-knock")
                points = []
                for key in ("ear-start", "ear-end", "knock-back"):
                    points.append(w.wait(key, lambda text: t if (t := Target.find(text)) and t.control == key else None))
                return *points, w.hit(name, "chamber", "knock-rows")

            w.tap(reading("meter"))
            w.tap(reading("mix")[3])
            start, end, _, _ = reading("selected")
            for name, positive in [("right", True), ("middle", False), ("left", False)]:
                a, b = (start, end) if positive else (end, start)
                command("xdotool", "mousemove", "--window", w.xid, a.x, a.y, "mousedown", 1)
                try:
                    command("xdotool", "mousemove", "--sync", "--window", w.xid, b.x, b.y)
                finally:
                    command("xdotool", "mouseup", 1)
                start, end, back, _ = reading(name)
            w.tap(back)
            instrument = reading("return")
            validate(states)
            ears_steps = w.steps.copy()
            w.tap(instrument)
            sonar_check.observe(w)
            if app.wait(timeout=125) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Missing native window")
            healthy(w.log.read_text(), w.pid, w.pid)
            (out / "ears.json").write_text(json.dumps({"states": states, "steps": ears_steps}, indent=2)+"\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
