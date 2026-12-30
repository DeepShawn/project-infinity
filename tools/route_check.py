"""Record and verify a route through a clean X11 window using physical controls."""
import json
import os
from pathlib import Path
from dataclasses import dataclass
from typing import Callable
import subprocess
import tempfile

if __package__:
    from .window_check import Window, command, healthy
    from .tide_check import verify_images
    from .ios_check import screen
else:
    from window_check import Window, command, healthy
    from tide_check import verify_images
    from ios_check import screen


@dataclass(frozen=True)
class MeasuredRoute:
    entry: list[tuple[str, str, str]]
    actions: list[tuple[str, str, str]]
    check: Callable[[dict], None]
    filename: str
    switch: str
    duration: int
    hold: frozenset[str] = frozenset()
    # Hold until the next observed, settled screen. Release even on failure.
    until_next: frozenset[str] = frozenset()

    # Variable paths may use the last *observed* state to choose the
    # next physical control. Re-derive the same route from logged states
    # on receipt, before accepting a step or an image.
    def path(self, states):
        yield from self.actions

    def target(self, tag, state):
        return tag

    def require(self, ok, why):
        if not ok:
            raise ValueError(f"{self.filename} unexpected {why}")

    def complete(self, out):
        report = json.loads((out / self.filename).read_bytes())
        log = (out / "log.txt").read_text()
        healthy(log, report["pid"], report["pid"])
        self.check(report["states"])
        states = report["states"]
        route = [(name, view, self.target(tag, states[name])) for name, view, tag in self.path(states)]
        self.require([(s["name"], s["screen"], s["control"]) for s in report["steps"]] == self.entry + route, "route")
        cursor = 0
        for step in report["steps"]:
            name, view = step["name"], step["screen"]
            if name in report["states"]:
                prefix = f"PROBE measure {view} "
                cursor = log.index(prefix, cursor) + len(prefix)
                self.require(json.loads(log[cursor:].splitlines()[0]) == report["states"][name], name)
            mark = "PROBE hit {screen} {control} {x} {y} {width} {height}".format(**step)
            cursor = log.index(mark, cursor) + len(mark)
            image = (out / (name + ".png")).read_bytes()
            self.require(screen(image) == (step["width"], step["height"]), name)
        verify_images(out, report, log)
        return report

    def observe(self, executable, folder):
        out = Path(folder).resolve()
        out.mkdir(parents=True, exist_ok=False)
        with tempfile.TemporaryDirectory() as data:
            env = dict(os.environ, INFINITY_DATA=data, **{self.switch: "1"})
            app = subprocess.Popen([executable, "--window", str(self.duration), "--out", str(out)], env=env)
            pressed = False
            try:
                w = Window(out, app=app)
                w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
                command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
                for step in self.entry:
                    w.tap(w.hit(*step, wide=False))
                states = {}
                for name, view, tag in self.path(states):
                    prefix = f"PROBE measure {view} "
                    states[name] = w.wait(name, lambda line: json.loads(line.split(prefix, 1)[1]) if prefix in line else None)
                    target = w.hit(name, view, self.target(tag, states[name]))
                    if pressed:
                        command("xdotool", "mouseup", "1")
                        pressed = False
                    if name in self.until_next:
                        pressed = True
                        command("xdotool", "mousemove", "--window", w.xid, target.x, target.y,
                                "mousedown", "1")
                    elif name in self.hold:
                        command("xdotool", "mousemove", "--window", w.xid, target.x, target.y,
                                "mousedown", "1", "sleep", "0.90", "mouseup", "1")
                    else:
                        w.tap(target)
                self.check(states)
                if app.wait(timeout=self.duration+26) != 0 or not (out/"window.png").is_file():
                    raise RuntimeError("Missing final frame")
                report = dict(pid=w.pid, steps=w.steps, states=states)
                (out/self.filename).write_text(json.dumps(report, indent=2)+"\n")
                self.complete(out)
            finally:
                if pressed:
                    subprocess.run(["xdotool", "mouseup", "1"], check=False)
                if app.poll() is None:
                    app.terminate()
                    app.wait(timeout=15)
