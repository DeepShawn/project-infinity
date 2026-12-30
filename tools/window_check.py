"""Drive a real window from outside the process. No simulated engine input."""
from dataclasses import asdict, dataclass
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile
import time

if __package__:
    from .android_pair import LOCAL as ANDROID, confirm as pair_package, debug_package
else:
    from android_pair import LOCAL as ANDROID, confirm as pair_package, debug_package


def application(out):
    record = out / "pair.json"
    package = out / "package.txt"
    chosen = debug_package(package.read_text().rstrip("\n")) if package.exists() else None
    if record.exists():
        verified = pair_package(json.loads(record.read_bytes()))
        if chosen is not None and chosen != verified:
            raise ValueError("Android package disagrees with installation record")
        return verified
    return chosen or ANDROID


def activity(name):
    return debug_package(name) + "/io.github.deepshawn.infinity.Game"


ERROR = re.compile(r"ANR in " + re.escape(ANDROID) + r"\b|FATAL EXCEPTION|Fatal signal|程序中断|图形错误")
HIT = re.compile(r"PROBE hit ([\w-]+) ([\w:-]+) (\d+) (\d+) (\d+) (\d+)")
PROBE_PID = re.compile(r"RustStdoutStderr\(\s*(\d+)\):[^\n]*?\bPROBE (?:hit|shown|hidden)\b")


@dataclass(frozen=True)
class Target:
    screen: str
    control: str
    x: int
    y: int
    width: int
    height: int

    @classmethod
    def find(cls, line):
        m = HIT.search(line)
        if not m:
            return None
        s, c, *n = m.groups()
        t = cls(s, c, *map(int, n))
        if not (0 <= t.x < t.width and 0 <= t.y < t.height):
            raise RuntimeError(f"Control outside window: {t}")
        return t


# Android's brief logcat stream includes other applications. Only a complete
# adjacent pair of lines, including the matching tag PID twice and the
# explicit process PID, can attribute a Java exception to a different app.
JAVA_CRASH = re.compile(
    r"^E/AndroidRuntime\( *(?P<pid>[1-9][0-9]*)\): FATAL EXCEPTION: [^\n]+\n"
    r"E/AndroidRuntime\( *(?P=pid)\): Process: (?P<owner>[\w.]+(?::[\w.]+)?), PID: (?P=pid)$",
    re.MULTILINE,
)


def healthy(log, before, now, *, android=False):
    for issue in ERROR.finditer(log):
        if android and issue[0] == "FATAL EXCEPTION":
            start = log.rfind("\n", 0, issue.start()) + 1
            pair = JAVA_CRASH.match(log, start)
            if (pair and issue.start() == log.find("FATAL EXCEPTION", start)
                    and pair["pid"] != before
                    and not pair["owner"].startswith(ANDROID.removesuffix(".debug"))):
                continue
        raise RuntimeError(f"Unhealthy process: {issue[0]}")
    if not re.fullmatch("[1-9][0-9]*", before) or now != before:
        raise RuntimeError(f"Window process changed: {before!r} to {now!r}")
    other = set(PROBE_PID.findall(log)) - {before}
    if other:
        raise RuntimeError(f"Android interaction came from a different process: {other}")


def android_pid(shell, package=ANDROID):
    """Require the exact main process. On older images pidof can exit 255
    while the original activity is still in the foreground. Take an
    independent process-table reading then, never reuse a cached PID."""
    try:
        value = shell("pidof", debug_package(package)).decode().strip()
    except subprocess.CalledProcessError as exc:
        if exc.returncode != 255:
            raise
        listing = shell("ps", "-A", "-o", "PID,ARGS").decode(errors="replace")
        matches = [row[0] for line in listing.splitlines()
                   if len(row := line.split()) >= 2 and row[1] == package]
        value = " ".join(matches)
        method = "ps"
    else:
        method = "pidof"
    if not re.fullmatch("[1-9][0-9]*", value):
        raise RuntimeError(f"No unique Android process via {method}: {value!r}")
    return value, method


def confirm(folder, android, *, api26=False):
    """Re-check the retained screenshots and process log at packaging time."""
    data = json.loads((folder / "window.json").read_text())
    if android and data.get("package", ANDROID) != application(folder):
        raise RuntimeError("Android window and installation disagree")
    steps = data["steps"]
    log = (folder / ("logcat.txt" if android else "log.txt")).read_text(errors="replace")
    healthy(log, data["pid"], data["pid"], android=android)
    for probe in data.get("probes", []):
        if probe["method"] not in ("ps", "pidof"):
            raise RuntimeError("Unknown process check")
        healthy(log, data["pid"], probe["pid"], android=android)
    sequence = [("wiki", "home", "wiki"), ("book", "guide", "wiki-first"),
                ("first", "guide", "wiki-exit"),
                ("title", "home", "letter"), ("letter", "letter", "send-star"),
                ("impact", "sandbox", "collect"), ("filters", "letter", "add-layer")]
    if android:
        if api26:
            if (folder / "sdk.txt").read_text().strip() != "26":
                raise RuntimeError("The minimum SDK test did not run on API 26")
        else:
            sequence.append(("sideways", "letter", "add-layer"))
        sequence.append(("back", "letter", "add-layer"))
        if not re.search("PROBE hidden.*PROBE shown", log, re.S):
            raise RuntimeError("No background/foreground cycle")
        if not api26 and "SELFTEST PASSED" not in (folder / "instrumentation.txt").read_text():
            raise RuntimeError("Missing instrumentation result")
    else:
        sequence.append(("portrait", "letter", "add-layer"))
    if [(s["name"], s["screen"], s["control"]) for s in steps] != sequence:
        raise RuntimeError("Missing or unordered window steps")
    if not api26 and (steps[0]["width"] > steps[0]["height"]) == (steps[-1]["width"] > steps[-1]["height"]):
        raise RuntimeError("Window did not rotate")
    if android and not api26 and (steps[0]["width"] >= steps[0]["height"]
                    or any(s["width"] <= s["height"] for s in steps[-2:])):
        raise RuntimeError("Expected portrait, then landscape before and after resume")
    if len({s["sha256"] for s in steps[:3]}) != 3:
        raise RuntimeError("Missing distinct native handbook views")
    if len({s["sha256"] for s in steps[3:7]}) < 4:
        raise RuntimeError("Screenshots did not change")
    for step in steps:
        name = step["name"]
        png = (folder / f"{name}.png").read_bytes()
        if (not png.startswith(b"\x89PNG\r\n\x1a\n") or len(png) < 1024
                or struct.unpack(">II", png[16:24]) != (step["width"], step["height"])
                or hashlib.sha256(png).hexdigest() != step["sha256"]):
            raise RuntimeError(f"Unexpected screenshot: {name}")
        signature = "PROBE hit {screen} {control} {x} {y} {width} {height}".format(**step)
        if not Target.find(signature) or signature not in log:
            raise RuntimeError(f"Missing recorded control: {name}")


def command(*args, timeout=45):
    return subprocess.check_output([str(a) for a in args], timeout=timeout)


class Window:
    def __init__(self, out, adb=None, app=None):
        self.out, self.adb, self.app = out, adb, app
        self.log = out / ("logcat.txt" if adb else "log.txt")
        self.probes = []
        self.package = application(out) if adb else None
        self.pid = self.process()
        self.index = 0
        self.xid = None
        self.steps = []
        self.start = time.monotonic()

    def process(self):
        if self.adb:
            pid, method = android_pid(self.shell, self.package)
            if not self.probes or self.probes[-1]["method"] != method or self.probes[-1]["pid"] != pid:
                print(f"Process via {method}: {pid}", flush=True)
                self.probes.append(dict(method=method, pid=pid))
            return pid
        if self.app.poll() is not None:
            raise RuntimeError("Window closed before the end of the test")
        return str(self.app.pid)

    def shell(self, *args):
        return command(self.adb, "shell", *args)

    def check(self, *, probe=True):
        s = self.log.read_text(errors="replace") if self.log.exists() else ""
        # A live logger can be between the two writes. Never accept a
        # truncated record, even when the game itself is still alive.
        if self.adb and "FATAL EXCEPTION" in s.rstrip("\n").rsplit("\n", 1)[-1]:
            time.sleep(0.15)
            s = self.log.read_text(errors="replace")
        healthy(s, self.pid, self.process() if probe else self.pid, android=bool(self.adb))
        return s

    def wait(self, what, match, limit=120):
        end = time.monotonic() + limit
        probe = 0.0
        while time.monotonic() < end:
            # Logcat is streaming continuously. Validate its events on each
            # poll. Starting Android shell processes several times per
            # second can overwhelm older emulator images. Read the live PID
            # on entry, every five seconds and again at every interaction.
            if not self.adb or time.monotonic() >= probe:
                text = self.check()
                probe = time.monotonic() + 5
            else:
                text = self.check(probe=False)
            lines = text.splitlines(keepends=True)
            while self.index < len(lines) and lines[self.index].endswith("\n"):
                line = lines[self.index]
                self.index += 1
                if result := match(line):
                    if self.adb:
                        self.check()
                    print(what, line.strip(), flush=True)
                    return result
            time.sleep(0.35)
        raise RuntimeError(f"Timeout waiting for {what}")

    def hit(self, name, screen, control, wide=None):
        def ready(line):
            t = Target.find(line)
            if t and (t.screen, t.control) == (screen, control) and (wide is None or (t.width > t.height) == wide):
                return t
            return None
        t = self.wait(name, ready)
        if self.adb:
            png = command(self.adb, "exec-out", "screencap", "-p")
        else:
            if not self.xid:
                self.xid = command("xdotool", "search", "--onlyvisible", "--pid", self.pid).decode().splitlines()[-1]
            # The game clock runs during capture. Use a bounded compression
            # level instead of spending seconds trying to shrink each PNG.
            png = command("import", "-window", self.xid,
                          "-define", "png:compression-level=3",
                          "-define", "png:compression-filter=5", "png:-")
        if len(png) < 1024 or not png.startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError("Missing window screenshot")
        if struct.unpack(">II", png[16:24]) != (t.width, t.height):
            raise RuntimeError("Window dimensions differ from the OS screenshot")
        (self.out / f"{name}.png").write_bytes(png)
        self.steps.append(dict(name=name, **asdict(t), elapsed=round(time.monotonic() - self.start, 3),
                               sha256=hashlib.sha256(png).hexdigest()))
        return t

    def tap(self, target):
        if self.adb:
            self.shell("input", "tap", target.x, target.y)
        else:
            command("xdotool", "mousemove", "--window", self.xid, target.x, target.y, "click", "1")

    def landscape(self):
        # Use the active DisplayRotation through WindowManager. A write to
        # Settings.System can be ignored or overwritten by the virtual display.
        self.shell("wm", "fixed-to-user-rotation", "enabled")
        self.shell("wm", "user-rotation", "lock", 1)
        with (self.out / "rotation.txt").open("wb") as f:
            for args in (("wm", "user-rotation"), ("wm", "fixed-to-user-rotation"),
                         ("dumpsys", "window", "displays")):
                f.write(self.shell(*args))

    def play(self, *, api26=False):
        self.tap(self.hit("wiki", "home", "wiki"))
        self.tap(self.hit("book", "guide", "wiki-first"))
        self.tap(self.hit("first", "guide", "wiki-exit"))
        self.tap(self.hit("title", "home", "letter"))
        self.tap(self.hit("letter", "letter", "send-star"))
        self.tap(self.hit("impact", "sandbox", "collect"))
        self.hit("filters", "letter", "add-layer")
        if self.adb:
            if not api26:
                self.landscape()
                self.hit("sideways", "letter", "add-layer", True)
            self.shell("input", "keyevent", "KEYCODE_HOME")
            self.wait("suspended", lambda s: "PROBE hidden" in s, 45)
            self.shell("am", "start", "-W", "-n", activity(self.package))
            self.wait("resumed", lambda s: "PROBE shown" in s, 45)
            self.hit("back", "letter", "add-layer", None if api26 else True)
        else:
            command("xdotool", "windowsize", self.xid, "400", "710")
            self.hit("portrait", "letter", "add-layer", False)
        self.check()
        report = dict(pid=self.pid, driver="adb" if self.adb else "X11", steps=self.steps)
        if self.adb:
            report["package"] = self.package
            report["probes"] = self.probes
        (self.out / "window.json").write_text(json.dumps(report, indent=2) + "\n")


def main(platform, folder, executable):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out / "window.json").unlink(missing_ok=True)
    if platform in ("android", "android-26"):
        command(executable, "shell", "am", "start", "-W", "-n", activity(application(out)), "--ez", "survey", "true")
        Window(out, adb=executable).play(api26=platform == "android-26")
        confirm(out, True, api26=platform == "android-26")
    elif platform == "linux":
        # The app receives only OS pointer events. Use isolated settings and
        # request the same timed window as the other desktop graphics checks.
        with tempfile.TemporaryDirectory() as data:
            env = dict(os.environ, INFINITY_DATA=data)
            app = subprocess.Popen([executable, "--window", "120", "--out", str(out)], env=env)
            try:
                Window(out, app=app).play()
                if app.wait(timeout=130) != 0 or not (out / "window.png").is_file():
                    raise RuntimeError("The native window did not close cleanly")
                confirm(out, False)
            finally:
                if app.poll() is None:
                    app.terminate()
                app.wait(timeout=15)
    else:
        raise ValueError(platform)


if __name__ == "__main__":
    if sys.argv[1:2] == ["android-log"]:
        confirm(Path(sys.argv[2]), True, api26=sys.argv[3] == "26")
    else:
        main(*sys.argv[1:])
