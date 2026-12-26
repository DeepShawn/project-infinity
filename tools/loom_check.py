"""Solve a browser-authored optical card in an unmodified Linux window."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from window_check import Window, command


def readback(executable, card, directory):
    incoming = Path(card).resolve()
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=True)
    copied = out / "three-halls.infinity"
    if copied.exists() or not 0 < incoming.stat().st_size <= 64:
        raise ValueError("Expected a short card and a fresh output directory")
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, XDG_DOWNLOAD_DIR=str(out), INFINITY_LOOM_TEST="1")
        app = subprocess.Popen([executable, str(incoming), "--window", "150", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            # Exercise the compact touch layout in an OS window as well as
            # the landscape device drawing used in other native tests.
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")

            def measure(**expected):
                prefix = "PROBE weave "
                q = w.wait("measure", lambda line: json.loads(line.split(prefix)[1]) if prefix in line else None, 60)
                if any(q.get(k) != v for k, v in expected.items()):
                    raise RuntimeError(f"Wrong measurement {q}, expected {expected}")
                return q

            desk = measure(guest=True, tested=False, lengths=[5, 7, 10], goal=20.14286)
            if "wire" in desk or "solutions" in desk:
                raise RuntimeError("Wiring escaped into the puzzle")
            w.tap(w.hit("card", "loom", "loom-play"))
            w.tap(w.hit("enter", "chamber", "ruler"))
            plain = measure(links=[1, 0, 3, 2, 5, 4], horizon=15, stamped=False, met=False)
            readings = []
            for i in [0, 3, 2, 5, 4, 1]:
                w.tap(w.hit("gate-" + str(i), "chamber", "ruler-port:" + str(i)))
                item = measure(stamped=False, selected=i if i % 2 == 0 else -1)
                readings.append(item)
            loop = readings[-1]
            if (loop.get("links") != [3, 4, 5, 0, 1, 2] or loop.get("path") != [0, 2, 4, 0]
                    or not loop.get("met") or loop.get("ratio") != 8 or loop.get("period") != 3
                    or not math.isclose(loop["horizon"], 5 + (7 + 10/2 + 5/4) * 8/7, abs_tol=1e-9)):
                raise RuntimeError(f"Wrong loop: {loop}")
            w.tap(w.hit("loop", "chamber", "ruler-stamp"))
            marked = measure(stamped=True, count=1, met=True)
            w.tap(w.hit("mark", "chamber", "ruler-stamp"))
            w.hit("walk", "chamber", "ruler")
            command("xdotool", "windowfocus", "--sync", w.xid)
            command("xdotool", "keydown", "w")
            try:
                won = w.hit("solved", "chamber", "next")
            finally:
                command("xdotool", "keyup", "w")
            w.tap(won)
            returned = measure(guest=True, tested=True, goal=desk["goal"])
            w.tap(w.hit("back", "loom", "loom-send"))
            measure(guest=True, tested=True, post=True)
            w.tap(w.hit("copy", "loom", "loom-file"))
            if app.wait(timeout=175) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Interrupted window check")
            if copied.read_bytes() != incoming.read_bytes():
                raise RuntimeError("An answer or another change travelled with the card")
            for key in ("visit", "loom", "draft1", "draft2", "draft3"):
                if (Path(profile) / (key+".save")).exists():
                    raise RuntimeError("Reading a guest card wrote a local draft")
            record = dict(desk=desk, start=plain, readings=readings, marked=marked,
                          result=returned, steps=w.steps)
            (out / "native-loom.json").write_text(json.dumps(record, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    readback(*sys.argv[1:])
