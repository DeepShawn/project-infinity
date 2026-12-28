"""Read a web-authored chart and answer it using OS clicks in a Linux window."""
import json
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
    answer = out / "wave-answer.infinity"
    if answer.exists() or not 0 < incoming.stat().st_size <= 64:
        raise ValueError("Expected a short chart and a fresh output directory")
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, XDG_DOWNLOAD_DIR=str(out), INFINITY_TRAVEL_TEST="1")
        app = subprocess.Popen([executable, str(incoming), "--window", "80", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            prefix = "PROBE reef 390 720 "

            def observe():
                return w.wait("measure", lambda line: json.loads(line.split(prefix)[1]) if prefix in line else None, 60)

            readings = []
            for i in range(24):
                q = observe()
                if q["panel"] != "water" or not q["guest"] or q["reply"] or q["phase"] != i or q["undo"]:
                    raise RuntimeError(f"Unexpected incoming chart {q}")
                readings.append(q)
                # Solve from the actual gauge readings. No phase or tower
                # positions from a fixture are passed to the window.
                low, high = q["readings"]
                if (low <= 30 and high >= 170) != q["correct"]:
                    raise RuntimeError(f"Incorrect decision {q}")
                control = "reef-send" if q["correct"] else "reef-more"
                w.tap(w.hit(f"phase-{i}", "reef", control, False))
                if q["correct"]:
                    break
            else:
                raise RuntimeError("Missing solution")
            if observe()["panel"] != "mail":
                raise RuntimeError("Could not open envelope")
            w.tap(w.hit("reply", "reef", "reef-file", False))
            if app.wait(timeout=100) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Interrupted window check")
            if not 0 < answer.stat().st_size <= 64 or answer.read_bytes() == incoming.read_bytes():
                raise RuntimeError("Expected an answer distinct from the chart")
            if (Path(profile) / "isobaths.save").exists():
                raise RuntimeError("Guest chart wrote a personal draft")
            record = dict(readings=readings, steps=w.steps)
            (out / "native-reef.json").write_text(json.dumps(record, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    readback(*sys.argv[1:])
