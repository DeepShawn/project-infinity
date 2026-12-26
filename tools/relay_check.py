"""Pass a phone's parallel timeline to a native player, then bring it home."""
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from window_check import Window, command


def carry(executable, incoming, out):
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    result = out / "infinity-relay.infinity"
    if result.exists():
        raise ValueError("Expected a fresh output directory")
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data, XDG_DOWNLOAD_DIR=str(out), INFINITY_TRAVEL_TEST="1")
        app = subprocess.Popen([executable, str(Path(incoming).resolve()), "--window", "100", "--out", str(out)],
                               env=env)
        try:
            w = Window(out, app=app)

            def measure():
                return w.wait("measure", lambda line: json.loads(line.split("PROBE measure ")[1])
                              if "PROBE measure " in line else None, 60)

            start = measure()
            if start["verified"] or start["tick"] or start["lives"] != 1:
                raise RuntimeError("Expected the beginning of a recording")
            w.tap(w.hit("start", "relay", "relay-end"))
            end = measure()
            if not end["verified"] or end["lives"] != 2 or not end["tick"]:
                raise RuntimeError("Expected a verified parallel room")
            w.tap(w.hit("checked", "relay", "take"))
            take = measure()
            if not take["guest"] or not take["paused"] or any(
                    take[k] != end[k] for k in ("tick", "hash", "lives")):
                raise RuntimeError("Takeover did not preserve the paused world")
            button = w.hit("handoff", "chamber", "m0")
            command("xdotool", "windowfocus", "--sync", w.xid)
            command("xdotool", "keydown", "d")
            try:
                w.tap(button)
                w.tap(w.hit("walk", "chamber", "pause"))
            finally:
                command("xdotool", "keyup", "d")
            edited = measure()
            distance = math.dist([take[k] for k in "xyzw"], [edited[k] for k in "xyzw"])
            if (edited["tick"] <= take["tick"] or edited["hash"] == take["hash"] or
                    not edited["paused"] or not edited["guest"] or not distance > 0.1):
                raise RuntimeError(f"Window did not respond to movement, {distance=}")
            w.tap(w.hit("changed", "chamber", "relay"))
            w.tap(w.hit("send", "relay", "export-reel"))
            if app.wait(timeout=120) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Interrupted window check")
            if not result.is_file() or result.read_bytes() == Path(incoming).read_bytes():
                raise RuntimeError("No changed recording")
            if (Path(data) / "visit.save").exists():
                raise RuntimeError("Guest play leaked into the primary visit")
            record = dict(start=start, verified=end, take=take, edited=edited, distance=distance, steps=w.steps)
            (out / "native-relay.json").write_text(json.dumps(record, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    carry(*sys.argv[1:])
