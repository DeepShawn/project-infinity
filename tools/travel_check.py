"""Open a real Web export with the Linux desktop game and return a changed file.

Run in a private X server with an isolated test file. Coordinates are observed
from the window, and all interaction uses X11. No storage is seeded or edited.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from postmark_check import window_grid
from window_check import Window, command


def travel(executable, incoming, out):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    returned = out / "infinity-journey.infinity"
    if returned.exists():
        raise ValueError("Expected a fresh output directory")
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, XDG_DOWNLOAD_DIR=str(out), INFINITY_TRAVEL_TEST="1")
        app = subprocess.Popen(
            [executable, str(Path(incoming).resolve()), "--window", "90", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)

            def inspect():
                return w.wait("journey", lambda s: json.loads(s.split("PROBE journey ")[1])
                              if "PROBE journey " in s else None, 60)

            def stars(name, before):
                w.tap(w.hit(name, "journey", "postmark"))
                mark = inspect()["stamp"]
                if not mark or mark["tag"] or mark["visible"] != mark["code"]:
                    raise RuntimeError("The full journey mark was not visible")
                w.tap(w.hit(name + "-back", "journey", "stamp-back"))
                if inspect() != before:
                    raise RuntimeError("Inspecting the mark changed the journey")
                return mark

            def shot(delivered, rain=False):
                def read(line):
                    if "PROBE shot " in line:
                        state = json.loads(line.split("PROBE shot ")[1])
                        if (state["room"] == 2 and state["delivered"] == delivered
                                and state["rain"] == rain and not state["flying"]):
                            return state
                state = w.wait("shot", read, 60)
                if (state["aim"] != [21, 35] or state["done"] != 1 or not state["marked"]
                        or not state["solved"] or not all(state["neighbours"])):
                    raise RuntimeError("The third room did not restore the Web solution")
                return state

            start = inspect()
            if (not start["preview"] or start["drafts"] != 0 or start["bodies"] != 3 or not start["tick"]
                    or start.get("depth") != 48 or start.get("second") != 54
                    or any(start[k] != 1 for k in ("bows", "rays", "ears", "tapes", "duets"))):
                raise RuntimeError("Expected a Web three-body snapshot without drawings")
            input_mark = stars("incoming-stars", start)
            w.tap(w.hit("preview", "journey", "carry"))
            w.tap(w.hit("imported", "home", "braid"))
            w.tap(w.hit("course", "braid", "sling"))
            w.tap(w.hit("range", "sling", "shot-room:2"))
            before = shot(False)
            target = w.hit("third", "sling", "shot-fire")
            # The physical button is held on the X server, including in
            # low frame rates. Never inject game state or fabricate a mark.
            command("xdotool", "mousemove", "--window", w.xid, target.x, target.y,
                    "mousedown", 1, "sleep", 0.8, "mouseup", 1)
            trial = shot(False, rain=True)
            if (trial["ready"] != 81 or trial["counts"] != [81]*3 or trial["clock"] != trial["duration"]
                    or not 0 < trial["duration"] <= 180):
                raise RuntimeError("The held launch did not finish all 81 pairs")
            w.tap(w.hit("rain", "sling", "shot-fire"))
            after = shot(True)
            w.tap(w.hit("landed", "sling", "shot-back"))
            w.tap(w.hit("exit", "braid", "seam-back"))
            w.tap(w.hit("sky", "home", "table"))
            w.tap(w.hit("world", "sandbox", "back"))
            w.tap(w.hit("home", "home", "studio"))
            w.tap(w.hit("draft", "studio", "echo"))
            # Wait for the actual OS-triggered save, never write a test record.
            deadline = time.monotonic() + 20
            while not (Path(data) / "transfer_data_draft1.save").is_file():
                w.check()
                if time.monotonic() > deadline:
                    raise RuntimeError("The drawing did not persist")
                time.sleep(0.12)
            w.tap(w.hit("echo", "studio", "back"))
            w.tap(w.hit("post", "home", "inbox"))
            w.tap(w.hit("inbox", "home", "journey"))
            finish = inspect()
            if finish["preview"] or finish["drafts"] != 1:
                raise RuntimeError("No locally created drawing to return")
            if any(finish[k] != start[k] for k in ("hash", "tick", "bodies", "bows", "rays", "ears", "tapes", "duets", "depth", "second")):
                raise RuntimeError("The paused world changed on the desktop")
            output_mark = stars("outgoing-stars", finish)
            if output_mark["code"] == input_mark["code"]:
                raise RuntimeError("The new drawing did not change the mark")
            w.tap(w.hit("export", "journey", "pack"))
            if app.wait(timeout=110) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("The timed native window did not close cleanly")
            # The snapshot named for the Back tap shows the entire grid.
            # Do this after exit to keep PNG decoding off the gameplay path.
            for side, mark in (("incoming", input_mark), ("outgoing", output_mark)):
                name = side + "-stars-back"
                step, = (s for s in w.steps if s["name"] == name)
                rgb = command("convert", out / (name + ".png"), "-depth", "8", "rgb:-")
                if window_grid(rgb, step) != mark["code"]:
                    raise RuntimeError(f"The {side} star map differs from the preview")
            if not returned.is_file() or returned.read_bytes() == Path(incoming).read_bytes():
                raise RuntimeError("Expected a new desktop export")
            if (Path(data) / "sandbox.save").exists() or (Path(data) / "draft1.save").exists():
                raise RuntimeError("Imported data leaked into the primary journey")
            report = dict(imported=start, exported=finish, nativeIn=input_mark, nativeOut=output_mark,
                          nativeAim=before, nativeRain=trial, nativeShot=after, steps=w.steps)
            (out / "travel.json").write_text(json.dumps(report, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    travel(*sys.argv[1:])
