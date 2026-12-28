"""Solve a two-emitter recording from the visible correlation bars in X11."""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

if __package__:
    from .window_check import Window, Target, command, healthy
    from .tide_check import verify_images
    from .ios_check import screen
else:
    from window_check import Window, Target, command, healthy
    from tide_check import verify_images
    from ios_check import screen

PREFIX = "PROBE sounding "
ENTRY = [("home", "home", "braid"), ("gate", "braid", "phase-sea"), ("coast", "ripple", "reverse")]
ACTIONS = [
    ("mirror", "return-ears:1"), ("stereo", "return-grid"),
    ("one", "return-save"), ("stored", "return-duet"),
    ("mixed", "duet-bars"), ("peak", "duet-cut"),
    ("residual", "duet-bars"), ("pair", "duet-confirm"),
    ("rescued", "duet-next"), ("again", "duet-exit"), ("leave", "return-back")
]


def require(condition):
    if not condition:
        raise ValueError("Incomplete or inconsistent wave observations")


def peak(bars):
    require(len(bars) == 35 and all(v is None or (type(v) in (float, int) and -1 <= v <= 1) for v in bars))
    high = max(v for v in bars if v is not None)
    require(high > 0)
    return bars.index(high)


def validate(s):
    require(set(s) == {k for k, _ in ACTIONS})
    for q in s.values():
        require(q["room"] == 0 and q["ready"] and q["cursor"] == 144 and not q["playing"])
    require(not s["mirror"]["stereo"] and s["mirror"]["found"] == 2)
    require(s["stereo"]["stereo"] and s["stereo"]["found"] == 1)
    require(s["one"]["choice"] == 7 and s["one"]["solved"] and not s["one"]["saved"])
    for k in ("stored", "leave"):
        require(s[k]["saved"] and s[k]["choice"] == 7 and s[k]["duet"] is None)
    a, b, c = [s[k]["duet"] for k in ("mixed", "residual", "rescued")]
    first, second = peak(a["bars"]), peak(b["bars"])
    require(first != second and a["bars"].count(None) == 0)
    require(a["anchor"] == -1 and a["energy"] == 1 and a["cuts"] == 0)
    require(s["peak"]["duet"] == a and s["peak"]["found"] == 0 and not s["peak"]["solved"])
    require(s["peak"]["choice"] == first and s["peak"]["score"] == a["bars"][first])
    require(b["anchor"] == first and b["bars"].count(None) == 1 and b["bars"][first] is None)
    require(b["round"] == a["round"] == c["round"] == 1)
    require(b["cuts"] == 1 and 0 < b["energy"] < 1 and b["bars"][second] > .9999)
    require(not b["landed"] and b["ratio"] is None and b["before"] is None)
    for k in ("pair", "rescued"):
        q = s[k]
        require(q["choice"] == second and q["solved"] and q["found"] == 1 and q["score"] == b["bars"][second])
        require(q["duet"]["before"] == a["bars"][second] and q["duet"]["bars"] == b["bars"])
    require(s["pair"]["duet"]["ratio"] is None and not s["pair"]["duet"]["landed"])
    require(c["landed"] and c["anchor"] == first and math.isclose(c["ratio"], .25, abs_tol=.0005))
    d = s["again"]["duet"]
    require(d["round"] == 2 and not d["landed"] and d["cuts"] == 0 and d["bars"] != a["bars"])
    peak(d["bars"])
    return first, second


def complete(out):
    report = json.loads((out / "undertow.json").read_bytes())
    log = (out / "log.txt").read_text()
    healthy(log, report["pid"], report["pid"])
    route = ENTRY + [(n, "undertow", c) for n, c in ACTIONS] + [("closed", "ripple", "reverse")]
    require([(t["name"], t["screen"], t["control"]) for t in report["steps"]] == route)
    states = report["states"]
    first, second = validate(states)
    print("Towers", first+1, second+1, "amplitude ratio", states["rescued"]["duet"]["ratio"])
    readings = [json.loads(line.split(PREFIX, 1)[1]) for line in log.splitlines() if PREFIX in line]
    i = 0
    for label, _ in ACTIONS:
        i = readings.index(states[label], i) + 1
    for step in report["steps"]:
        require(screen((out / (step["name"]+".png")).read_bytes()) == (step["width"], step["height"]))
    verify_images(out, report, log)
    return report


def observe(executable, folder):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, INFINITY_UNDERTOW_TEST="1")
        app = subprocess.Popen([executable, "--window", "95", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit(*ENTRY[0], wide=False))
            for step in ENTRY[1:]:
                w.tap(w.hit(*step))
            states = {}
            for label, control in ACTIONS:
                q = w.wait(label, lambda line: json.loads(line.split(PREFIX, 1)[1]) if PREFIX in line else None)
                states[label] = q
                rect = None
                if control in ("return-grid", "duet-bars"):
                    area = re.compile(r"PROBE area " + control + r" (\d+) (\d+) (\d+) (\d+)")
                    rect = w.wait("bounds", lambda line: tuple(map(int, m.groups())) if (m := area.search(line)) else None)
                point = w.hit(label, "undertow", control)
                if rect:
                    x, y, width, height = rect
                    u, v = (.5, 1.5/7) if control == "return-grid" else ((peak(q["duet"]["bars"])+.5)/35, .5)
                    require(0 <= x < x+width <= point.width and 0 <= y < y+height <= point.height)
                    point = Target("undertow", control, round(x+u*width), round(y+v*height), point.width, point.height)
                w.tap(point)
            w.hit("closed", "ripple", "reverse")
            validate(states)
            if app.wait(timeout=110) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Missing final frame")
            report = dict(pid=w.pid, steps=w.steps, states=states)
            (out / "undertow.json").write_text(json.dumps(report, indent=2)+"\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
