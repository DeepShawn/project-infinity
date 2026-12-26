"""Use an X11 pointer on the shipping game. Only read the navigation log."""
from dataclasses import replace
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

if __package__:
    from .window_check import Window, Target, command, healthy
else:
    from window_check import Window, Target, command, healthy


def complete(out):
    record = json.loads((out / "voyage.json").read_text())
    states = record["stations"]
    last = states["lit"]
    check = (states["coast"]["tiles"] == 64 and states["coast"]["block"] == "flood"
             and states["lens"]["starts"] == [420, 0, 0]
             and states["late"]["block"] == "arch"
             and states["late"]["tick"] == states["collision"]["now"]
             and states["collision"]["stopped"] and states["before"]["paused"]
             and states["before"]["now"] + 20 == states["collision"]["now"]
             and states["pier"]["starts"] == [420, 687, 0]
             and last["starts"] == [420, 687, 746] and last["leg"] == 3
             and last["now"] == 3104 and last["index"] == 0
             and 0 < last["light"] < math.sin(math.pi / 45)
             and last["tide"] - last["bed"] >= 1.5)
    if not check:
        raise ValueError("Invalid native tidal crossing")
    log = (out / "log.txt").read_text()
    if not set(states).issuperset({"coast", "lens", "pier", "lit"}):
        raise ValueError("Missing soundings")
    for name, v in states.items():
        if not any(json.loads(s.split("PROBE tide ")[1]) == v for s in log.splitlines() if "PROBE tide " in s):
            raise ValueError("Missing readback " + name)
    names = [step["name"] for step in record["steps"]]
    if names[:2] != ["home", "atlas"] or names[-2:] != ["lit", "arrival"]:
        raise ValueError("Missing visit")
    verify_images(out, record, log)
    return record


def verify_images(out, record, log):
    for step in record["steps"]:
        if not step["name"].replace("-", "").isalnum():
            raise ValueError("Unexpected file name")
        image = (out / (step["name"] + ".png")).read_bytes()
        signature = "PROBE hit {screen} {control} {x} {y} {width} {height}".format(**step)
        if not Target.find(signature) or signature not in log or sha256(image).hexdigest() != step["sha256"]:
            raise ValueError("Window mismatch")


def cross(executable, directory):
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, INFINITY_COAST_TEST="1")
        app = subprocess.Popen([executable, "--window", "190", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit("home", "home", "rooms", wide=False))
            w.tap(w.hit("atlas", "atlas", "beacon"))
            readings = {}

            def station(name, button="beacon-sail", **want):
                def match(line):
                    if "PROBE tide " in line:
                        q = json.loads(line.split("PROBE tide ")[1])
                        if q["ready"] and all(q[k] == v for k, v in want.items()):
                            return q
                    return None
                q = w.wait(name, match, 65)
                readings[name] = q
                points = {}
                if q["moving"]:
                    # Paused in mid-flight, so the departure dial is not a
                    # touch target. Verify the continue button before typing.
                    points["beacon-sail"] = w.hit(name, "beacon", "beacon-sail")
                elif q["leg"] < 3:
                    dial = w.wait("dial", lambda s: list(map(int, s.split("PROBE dial ")[1].split()))
                                  if "PROBE dial " in s else None)
                    points["dial"] = dial
                    for key in ["beacon-less", "beacon-more", "beacon-undo", "beacon-backtime"]:
                        if key == button or (button == "beacon-sail" and key in ("beacon-less", "beacon-more")):
                            points[key] = w.wait(key, lambda s: t if (t := Target.find(s)) and t.control == key else None)
                    target = w.hit(name, "beacon", "beacon-sail")
                    points["beacon-sail"] = target
                else:
                    target = w.hit(name, "beacon", "beacon-land")
                    points["beacon-land"] = target
                return q, points

            def adjust(current, minute, name, block):
                q, points = current
                a, b, y = points["dial"]
                start = q["range"][0]
                x = round(a + (b-a) * (minute-start) / (810-start))
                w.tap(replace(points["beacon-sail"], x=x, y=y))
                for i in range(4):
                    q, points = station(name if i == 0 else name + "-" + str(i), moving=False)
                    if q["depart"] == minute:
                        if q["block"] != block:
                            raise RuntimeError("Unexpected forecast " + str(q))
                        # Keep just the final, corrected reading for comparisons.
                        readings[name] = q
                        w.tap(points["beacon-sail"])
                        return
                    w.tap(points["beacon-more" if q["depart"] < minute else "beacon-less"])
                raise RuntimeError("Could not set departure")

            adjust(station("coast", leg=0), 420, "walk", "clear")
            adjust(station("lens", leg=1), 712, "late", "arch")
            _, hits = station("collision", "beacon-backtime", stopped=True)
            w.tap(hits["beacon-backtime"])
            station("before", moving=True, paused=True)
            command("xdotool", "windowfocus", "--sync", w.xid)
            command("xdotool", "key", "--delay", "110", "z")
            adjust(station("retry", moving=False, stopped=False), 687, "slip", "clear")
            adjust(station("pier", leg=2), 746, "return", "clear")
            _, hits = station("lit", leg=3)
            w.tap(hits["beacon-land"])
            w.hit("arrival", "explore", "back")
            if app.wait(timeout=206) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Missing native window")
            healthy(w.log.read_text(), w.pid, w.pid)
            if (Path(profile) / "explore.save").exists() or not (Path(profile) / "crossings.save").is_file():
                raise RuntimeError("Unexpected save path")
            (out / "voyage.json").write_text(json.dumps({"stations": readings, "steps": w.steps}, indent=2) + "\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    cross(*sys.argv[1:])
