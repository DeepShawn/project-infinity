"""Use a web-authored circuit and independently solve it in a native window."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from detour_check import check_flight, require
from window_check import Window, command

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from benchmarks.detour import solve


def readback(executable, card, directory):
    incoming = Path(card).resolve()
    out = Path(directory).resolve()
    out.mkdir(parents=True, exist_ok=False)
    require(0 < incoming.stat().st_size <= 64, "letter length")
    answer = out / "detour-reply.infinity"
    signals, groups = solve()
    with tempfile.TemporaryDirectory() as profile:
        env = dict(os.environ, INFINITY_DATA=profile, XDG_DOWNLOAD_DIR=str(out),
                   INFINITY_ARMILLARY_TEST="1")
        app = subprocess.Popen([executable, str(incoming), "--window", "54", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            prefix = "PROBE measure armillary "

            def observe():
                return w.wait("flight", lambda line: json.loads(line.split(prefix)[1]) if prefix in line else None, 55)

            first = observe()
            source = tuple(first["source"])
            target = signals[source]
            choices = [p for p in groups[target] if first["lost"] not in p]
            require(first["lost"] in source and len(choices) == 1, "ambiguous puzzle")
            reply, = choices
            readings = []
            for i in range(7):
                state = observe() if i else first
                check_flight(state, list(reply[:i]), f"step {i}", guest=True)
                require(not state["received"] and not state["hint"] and state["kept"] is (i == 6), "unearned answer")
                readings.append(state)
                control = f"port:{reply[i]}" if i < 6 else "post-send"
                w.tap(w.hit(f"hop-{i}", "armillary", control, False))
            require(observe()["outbox"], "envelope")
            w.tap(w.hit("reply", "armillary", "post-file", False))
            require(app.wait(timeout=78) == 0 and (out / "window.png").is_file(), "window")
            require(0 < answer.stat().st_size <= 64 and answer.read_bytes() != incoming.read_bytes(), "reply")
            require(not (Path(profile) / "detour.save").exists(), "visitor overwrote a local composition")
            record = dict(readings=readings, steps=w.steps)
            (out / "native-letter.json").write_text(json.dumps(record, indent=2) + "\n")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=15)


if __name__ == "__main__":
    readback(*sys.argv[1:])
