"""Measure the three telescopes using real X11 clicks on an empty profile."""
from dataclasses import replace
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

if __package__:
    from .tide_check import verify_images
    from .window_check import Window, Target, command, healthy
else:
    from tide_check import verify_images
    from window_check import Window, Target, command, healthy


def complete(out):
    data = json.loads((out / "observed.json").read_text())
    log = (out / "log.txt").read_text()
    states = data["exposures"]
    final = states["photo"]
    if not (states["first"]["works"] == [1, 1, 0] and states["pair"]["works"] == [1, 3, 2]
            and states["pair"]["light"][2] == -1 and states["pair"]["mask"] == 0
            and states["glass"]["mask"] == 4 and states["glass"]["light"][2] >= 0
            and states["near"]["time"] == 438 and not states["near"]["match"]
            and not states["aligned"]["captured"] and states["aligned"]["match"]
            and final["time"] == 439 and final["mask"] == 4 and final["captured"] and final["match"]
            and final["light"] == states["aligned"]["light"]):
        raise ValueError("Missing eclipse observations")
    a, b, c = final["light"]
    if not (b == 1 and abs(a - .773634851) < .000001 and abs(c - .767355625) < .000001):
        raise ValueError("Incorrect solar coverage")
    records = [json.loads(s.split("PROBE sky ")[1]) for s in log.splitlines() if "PROBE sky " in s]
    if any(entry not in records for entry in states.values()):
        raise ValueError("Missing native observations")
    steps = [s["name"] for s in data["steps"]]
    if steps[:5] != ["home", "atlas", "first", "pair", "glass"] or steps[-3:] != ["aligned", "photo", "town"]:
        raise ValueError("Incomplete survey")
    verify_images(out, data, log)
    return data


def observe(executable, directory):
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, INFINITY_UMBRA_TEST="1")
        app = subprocess.Popen([executable, "--window", "115", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit("home", "home", "rooms", wide=False))
            w.tap(w.hit("atlas", "atlas", "umbra"))
            readings = {}

            def station(name):
                def match(line):
                    if "PROBE sky " in line:
                        q = json.loads(line.split("PROBE sky ")[1])
                        if q["ready"]:
                            return q
                    return None
                status = w.wait(name, match, 75)
                dial = w.wait("clock", lambda s: list(map(int, s.split("PROBE dial ")[1].split()))
                              if "PROBE dial " in s else None)
                points = {}
                for key in ["west", "sky-minus", "sky-plus", "street"]:
                    points[key] = w.wait(key, lambda s: t if (t := Target.find(s)) and t.control == key else None)
                points["main"] = w.hit(name, "umbra", "sky-shot" if status["pair"] else "sky-book")
                readings[name] = status
                return status, dial, points

            _, _, keys = station("first")
            w.tap(keys["main"])
            _, _, keys = station("pair")
            w.tap(keys["west"])
            _, (a, b, y), keys = station("glass")
            w.tap(replace(keys["main"], x=round(a + (b-a) * 438 / 720), y=y))
            for n in range(4):
                state, _, keys = station("clock-" + str(n))
                if state["time"] == 438:
                    readings["near"] = state
                    break
                w.tap(keys["sky-plus" if state["time"] < 438 else "sky-minus"])
            else:
                raise RuntimeError("Clock did not settle")
            w.tap(keys["sky-plus"])
            _, _, keys = station("aligned")
            w.tap(keys["main"])
            _, _, keys = station("photo")
            w.tap(keys["street"])
            w.hit("town", "explore", "back")
            if app.wait(timeout=135) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Missing native window")
            healthy(w.log.read_text(), w.pid, w.pid)
            if (Path(profile) / "explore.save").exists() or (Path(profile) / "annals.save").exists():
                raise RuntimeError("Expedition leaked into the player's world")
            if not (Path(profile) / "negatives.save").is_file():
                raise RuntimeError("Missing plate")
            (out / "observed.json").write_text(json.dumps({"exposures": readings, "steps": w.steps}, indent=2) + "\n")
            complete(out)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    observe(*sys.argv[1:])
