"""Hold and move the OS pointer in the shipped sandbox on an X11 display."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

if __package__:
    from .tide_check import verify_images
    from .window_check import Window, command, healthy
else:
    from tide_check import verify_images
    from window_check import Window, command, healthy

PROBE = "PROBE ray "
NAMES = ["paused", "inward", "outward", "released"]

CLOCK = "PROBE clock "
SAMPLES = ["opened", "pair", "horizon", "rings", "lifted"]


def check_clocks(samples):
    if set(samples) != set(SAMPLES):
        raise ValueError("Incomplete ring observations")
    a, pair, inner, outer, final = (samples[k] for k in SAMPLES)
    if (a["stage"] != 0 or a["dial"] != [48, 1, 0] or a["book"] != 0
            or a["solar"] != 400 or a["probe"] is not None or pair != final
            or abs(a["seconds"] - 8*math.pi**2*400*31557600/632.41077**3) > 1e-6
            or pair["dial"] != [165, 33, 60] or pair["stage"] != 2
            or pair["probe"] is not None or pair["book"] or pair["clock"] != 0):
        raise ValueError("Wrong station or preview affected the clock")
    for event in (inner, outer):
        if {**event, "probe": None} != pair:
            raise ValueError("A held pointer changed the calibration")
    dark = inner["probe"]
    if (not 0 <= dark["r"] < 0.1 or dark["rate"] is not None
            or dark["passages"] != [None, None]):
        raise ValueError("A clock cannot hover inside the horizon")
    ring = outer["probe"]
    r, rate, events = (ring[k] for k in ("r", "rate", "passages"))
    if not (3.1 < r < 4.6 and abs(rate-math.sqrt((1-1/r)/.8)) < 1e-10 and len(events) == 2):
        raise ValueError("Incorrect ring radius or clock rate")
    for j, ((p, t), (q, u)) in enumerate(events):
        lag = 0 if j == 0 else pair["dial"][2]/4
        arrival = pair["arrivals"][j]
        phase = arrival / math.sqrt(200)
        phi = (4*math.pi+phase if j == 0 else 2*math.pi-phase)+pair["errors"][j]
        if not (0 < p < q and lag*rate < t < u and abs(p+q-phi) < 1e-9
                and abs(t+u-(arrival+lag)*rate) < 1e-9):
            raise ValueError("Passages inconsistent with flight or launch delay")


def check_states(states, width, height):
    if set(states) != set(NAMES) or (width, height) != (390, 720):
        raise ValueError("Missing observations or wrong viewport")
    start = states["paused"]
    if (start != states["released"] or start["needle"] is not None or start["selected"]
            or start["tick"] <= 0 or len(start["hash"]) != 16):
        raise ValueError("Releasing the pointer changed the paused world")
    for name in NAMES[1:3]:
        if {**states[name], "needle": None} != start:
            raise ValueError("Optical reading changed the world or camera")
    a, b = (states[k]["needle"] for k in NAMES[1:3])
    r = a["observer"]
    if not (r > 1.5 and b["observer"] == r):
        raise ValueError("Moved observer")
    shadow = math.asin(1.5 * math.sqrt(3 * (1 - 1/r)) / r)
    x, y = width / 2, height / 2
    offset = math.ceil(1.07 * math.tan(shadow)*y/.62) + 1
    if (a["at"] != [x, y] or b["at"] != [x+offset, y] or
            a["state"] != "horizon" or b["state"] != "infinity"
            or a["inverse"] != 1 or b["inverse"] != 0):
        raise ValueError("Incorrect ray capture or OS coordinates")
    angle = math.atan(offset*.62/y)
    if not (abs(a["angle"]) < 1e-7 and abs(b["angle"]-angle) < 1e-7
            and abs(a["shadow"]-shadow) < 1e-10 and a["shadow"] == b["shadow"]
            and abs(b["impact"]-math.sin(angle)*r/math.sqrt(1-1/r)) < 1e-5
            and 0 < shadow < angle and 2 <= a["points"] <= 1026
            and 40 < b["points"] <= 1026 and 0 <= a["phi"] < 1e-6
            and math.pi < b["phi"] < 40):
        raise ValueError("Measured angles or trajectory inconsistent with the lens")


def complete(out):
    data = json.loads((out / "optics.json").read_text())
    log = (out / "log.txt").read_text()
    steps = data["steps"]
    expected = ["home", "scene", "running", *NAMES, "clock", "opened", "choose", *SAMPLES[1:], "return", "resumed"]
    if [s["name"] for s in steps] != expected:
        raise ValueError("Incomplete optical window test")
    records = [json.loads(line.split(PROBE)[1]) for line in log.splitlines() if PROBE in line]
    cursor = 0
    for name in NAMES:
        cursor = records.index(data["states"][name], cursor) + 1
    dimensions = {(s["width"], s["height"]) for s in steps}
    if len(dimensions) != 1:
        raise ValueError("Unexpected resize")
    check_states(data["states"], *dimensions.pop())
    if data["resume"] != data["states"]["released"] or data["resume"] not in records[cursor:]:
        raise ValueError("Optical bench did not return the paused world intact")
    check_clocks(data["clocks"])
    clocks = [json.loads(line.split(CLOCK)[1]) for line in log.splitlines() if CLOCK in line]
    cursor = 0
    for name in SAMPLES:
        cursor = clocks.index(data["clocks"][name], cursor) + 1
    verify_images(out, data, log)
    return data


def observe(executable, directory):
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, INFINITY_OPTICS_TEST="1")
        app = subprocess.Popen([executable, "--window", "60", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit("home", "home", "table", wide=False))
            w.tap(w.hit("scene", "sandbox", "scene:4"))
            w.tap(w.hit("running", "sandbox", "lever"))
            states = {}

            def record(name):
                states[name] = w.wait(name, lambda line: json.loads(line.split(PROBE)[1]) if PROBE in line else None)
                w.hit(name, "sandbox", "lever")

            record("paused")
            command("xdotool", "mousemove", "--window", w.xid, 195, 360, "mousedown", 1)
            try:
                record("inward")
                shadow = states["inward"]["needle"]["shadow"]
                d = math.ceil(1.07*math.tan(shadow)*360/.62)+1
                command("xdotool", "mousemove", "--window", w.xid, 195+d, 360)
                record("outward")
            finally:
                command("xdotool", "mouseup", 1)
            record("released")
            w.tap(w.hit("clock", "sandbox", "photon-clock"))
            readings = {}

            def measure(name):
                readings[name] = w.wait(name, lambda line: json.loads(line.split(CLOCK)[1]) if CLOCK in line else None)
                return w.hit(name, "bezel", "echo-probe")

            measure("opened")
            w.tap(w.hit("choose", "bezel", "echo-room:2"))
            plate = measure("pair")
            command("xdotool", "mousemove", "--window", w.xid, plate.x, plate.y, "mousedown", 1)
            try:
                measure("horizon")
                command("xdotool", "mousemove", "--window", w.xid, plate.x+115, plate.y)
                measure("rings")
            finally:
                command("xdotool", "mouseup", 1)
            measure("lifted")
            w.tap(w.hit("return", "bezel", "echo-back"))
            resume = w.wait("resumed", lambda line: json.loads(line.split(PROBE)[1]) if PROBE in line else None)
            w.hit("resumed", "sandbox", "lever")
            if app.wait(timeout=80) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Missing native window")
            healthy(w.log.read_text(), w.pid, w.pid)
            (out / "optics.json").write_text(json.dumps({
                "states": states, "steps": w.steps, "clocks": readings, "resume": resume
            }, indent=2)+"\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
