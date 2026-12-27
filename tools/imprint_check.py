"""Read the browser's impressions, solve by OS clicks, and hand the mould back."""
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
    copied = out / "impressions.infinity"
    if copied.exists() or incoming.stat().st_size != 97:
        raise ValueError("Expected a CAST card and a clean directory")
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, XDG_DOWNLOAD_DIR=str(out), INFINITY_IMPRINT_TEST="1")
        app = subprocess.Popen([executable, str(incoming), "--window", "100", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")

            def read(view, pose, solved=False):
                prefix = "PROBE crystal 390 720 "
                q = w.wait("crystal", lambda s: json.loads(s.split(prefix)[1]) if prefix in s else None, 60)
                expected = dict(mode="guest", stone="正十六胞体", view=view, degrees=pose,
                                count=0, dials=3, exact=solved)
                if any(q.get(k) != v for k, v in expected.items()):
                    raise RuntimeError(f"Expected {expected}, observed {q}")
                return q

            history = [read("Desk", [0, 0, 0])]
            for i, (button, pose) in enumerate([
                ("cast-up:0", [15, 0, 0]), ("cast-up:0", [30, 0, 0]),
                ("cast-down:1", [30, -15, 0]), ("cast-up:2", [30, -15, 15]),
            ]):
                w.tap(w.hit("turn-" + str(i), "imprint", button))
                history.append(read("Desk", pose, i == 3))
            w.tap(w.hit("check", "imprint", "cast-check"))
            won = read("Success", [30, -15, 15], True)
            w.tap(w.hit("forward", "imprint", "cast-forward"))
            export = read("Export", [30, -15, 15], True)
            w.tap(w.hit("save", "imprint", "cast-file"))
            if app.wait(timeout=125) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Interrupted impression transfer")
            if copied.read_bytes() != incoming.read_bytes():
                raise RuntimeError("Re-exported mould changed")
            if (Path(profile) / "facets.save").exists():
                raise RuntimeError("Solving a guest mould touched the personal album")
            (out / "native-imprint.json").write_text(json.dumps(
                dict(history=history, won=won, export=export, steps=w.steps), indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    readback(*sys.argv[1:])
