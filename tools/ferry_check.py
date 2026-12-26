"""Open a Web chart on Linux, solve it in the real window and export both worlds."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from window_check import Window


def crossing(executable, incoming, out):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    result = out / "infinity-orbits.infinity"
    if result.exists():
        raise ValueError("Expected a fresh output directory")
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, XDG_DOWNLOAD_DIR=str(out), INFINITY_FERRY_TEST="1")
        app = subprocess.Popen([executable, str(Path(incoming).resolve()), "--window", "90", "--out", str(out)],
                               env=env)
        try:
            w = Window(out, app=app)

            def observe(probe="ferry", **expected):
                prefix = f"PROBE {probe} "
                q = w.wait(probe, lambda line: json.loads(line.split(prefix)[1])
                           if prefix in line else None, 60)
                if any(q.get(k) != v for k, v in expected.items()):
                    raise RuntimeError(f"Unexpected trajectory: {q}, expected {expected}")
                return q

            original = observe(mode="letter", axis=0, index=3, turn=0, success=False, course=2, time=270)
            if original["ratio"] <= 1:
                raise RuntimeError("Unchanged settings should miss this target")
            # Match the chart at the middle of the timing dial and five
            # degrees into W. Do not pass a solver result to the program.
            w.tap(w.hit("open", "harbor", "ferry-rule"))
            middle = observe(index=15, gate=120, axis=0, turn=0, flying=False)
            w.tap(w.hit("axis", "harbor", "ferry-axis:2"))
            observe(axis=2, index=15, turn=0)
            w.tap(w.hit("plus", "harbor", "ferry-inc"))
            forecast = observe(axis=2, index=15, turn=1, success=False, ratio=0, flying=False)
            w.tap(w.hit("launch", "harbor", "ferry-launch"))
            arrived = observe(axis=2, index=15, turn=1, success=True, ratio=0, flying=True, line=1, time=270)
            if arrived["hash"] != original["target"] or forecast["hash"] != arrived["hash"]:
                raise RuntimeError("Forecast and flight must agree with the reconstructed goal")
            w.tap(w.hit("rendezvous", "harbor", "ferry-post"))
            station = observe("post", task=3, gate=120, turn=1, playing=False, finished=False,
                              passed=0, success=False, hash=arrived["hash"])
            w.tap(w.hit("station", "postlight", "post-launch"))
            mail = observe("post", task=3, playing=False, finished=True,
                           selected=0, passed=0, success=False, sent=[145, 195, 245])
            if not mail["images"] or mail["received"] != sorted(range(3), key=mail["arrivals"].__getitem__):
                raise RuntimeError("No exposure or unexpected delivery order")
            w.tap(w.hit("received", "postlight", "post-letter:1"))
            chosen = observe("post", task=3, finished=True, focus=mail["arrivals"][1])
            if abs(chosen["images"][chosen["selected"]]-195) > 1e-6:
                raise RuntimeError("The receipt did not focus on its sender")
            w.tap(w.hit("choose", "postlight", "post-visit"))
            w.tap(w.hit("past", "sandbox", "back"))
            history = observe("post", task=3, selected=chosen["selected"], finished=True, time=195, tick=198)
            if history["hash"] == arrived["hash"]:
                raise RuntimeError("Past emission and arrival must open different histories")
            w.tap(w.hit("resume", "postlight", "post-back"))
            observe(mode="letter", hash=arrived["hash"], success=True, paused=True)
            w.tap(w.hit("both", "harbor", "ferry-world"))
            w.tap(w.hit("orbits", "sandbox", "menu"))
            w.tap(w.hit("laws", "sandbox", "tab:2"))
            w.tap(w.hit("export", "sandbox", "export"))
            if app.wait(timeout=120) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Interrupted window check")
            if not result.is_file() or result.stat().st_size <= Path(incoming).stat().st_size:
                raise RuntimeError("Full histories were not exported")
            if any((Path(data) / (slot+".save")).exists() for slot in ("sandbox", "parcel", "charts")):
                raise RuntimeError("A temporary flight overwrote a player document")
            record = dict(original=original, middle=middle, forecast=forecast, arrived=arrived,
                          station=station, mail=mail, chosen=chosen, history=history, steps=w.steps)
            (out / "native-ferry.json").write_text(json.dumps(record, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    crossing(*sys.argv[1:])
