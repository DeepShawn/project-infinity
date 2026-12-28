"""Test the desktop chooser boundary. Only the external zenity process
is replaced. The X11 window, clicks, file reader and guest are real."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

if __package__:
    from .window_check import Window, command, healthy
    from .ios_check import screen
    from .tide_check import verify_images
else:
    from window_check import Window, command, healthy
    from ios_check import screen
    from tide_check import verify_images

REEF = "4oieVwGvH9NVIAoBUkVFRhoBAACABwIACgEFXgOeA_8"
AXIOM = "4oieVwE8NIXeCwsBQVhJTwUBFQAaAA"
GUEST = "PROBE guest "
STALE = "已忽略过期的文件选择"
ROUTE = [
    ("before", "home", "inbox"),
    ("dismiss", "home", "close-inbox"),
    ("first", "home", "open-file"),
    ("again", "home", "inbox"),
    ("second", "home", "open-file"),
    ("after", "home", "open-file"),
    ("proof", "axiom", "proof-back"),
]
# The test driver can control when a path becomes available. It cannot
# transmit an answer, inject an event or write to the game's data folder.
CHOOSER = """#!/usr/bin/env python3
from pathlib import Path
import sys, time
folder = Path(__file__).parent
if "--file-selection" not in sys.argv:
    sys.exit(2)
try:
    (folder/"pending").touch(exist_ok=False)
except FileExistsError:
    print(folder/"第二封.infinity")
else:
    for _ in range(600):
        if (folder/"release").is_file():
            print(folder/"第一封.infinity")
            break
        time.sleep(.05)
    else:
        sys.exit(3)
"""


def validate_bridges(log):
    """Verify the captured reads, not just that the host processes exited."""
    lines = log.splitlines()
    sizes = [0, 1, 127, 129, 65535, 65536, 65537, 193719, 67108864, 67108865, 134217728]
    if len(lines) != len(sizes) + 3:
        raise ValueError("Incomplete document provider transcript")
    prefix = "Java heap limit "
    value = lines[0].removeprefix(prefix)
    if not lines[0].startswith(prefix) or not value.isdecimal() or not 0 < int(value) <= 16 << 20:
        raise ValueError("Unexpected Java heap")
    for size, row in zip(sizes, lines[1:-2], strict=True):
        count = min(size, (64 << 20) + 1)
        if row != f"Input {size}, consumed {count}, reused 65536":
            raise ValueError("Invalid or incomplete JNI read")
    if lines[-2] != "JNI cancelled at 0 and 131072 bytes, delivered exactly two intact files":
        raise ValueError("Missing JNI cancellation check")
    if lines[-1] != "C ABI passed a UTF-8 path twice, discarded stale and replayed visits, rejected four invalid inputs":
        raise ValueError("Missing C ABI check")
    return int(value)


def validate(report, log):
    steps = report["steps"]
    if [(s["name"], s["screen"], s["control"]) for s in steps] != ROUTE:
        raise ValueError("Missing inbox interaction")
    if report.get("chooser") != "controlled" or report.get("guest") != {"point": 21, "witness": 21}:
        raise ValueError("Wrong guest")
    if steps[4]["width"] == steps[5]["width"]:
        raise ValueError("The second visit was not observed again")
    hits = ["PROBE hit {screen} {control} {x} {y} {width} {height}".format(**s) for s in steps]
    events = hits[:5] + [STALE, hits[5], GUEST, hits[6]]
    offset = 0
    for event in events:
        offset = log.index(event, offset) + len(event)
    guests = [json.loads(line.split(GUEST, 1)[1]) for line in log.splitlines() if GUEST in line]
    if guests != [report["guest"]] or log.count(STALE) != 1:
        raise ValueError("Guest did not follow the cancelled selection")


def complete(out):
    report = json.loads((out / "documents.json").read_bytes())
    log = (out / "log.txt").read_text()
    healthy(log, report["pid"], report["pid"])
    validate(report, log)
    for item in report["steps"]:
        image = out / (item["name"] + ".png")
        if screen(image.read_bytes()) != (item["width"], item["height"]):
            raise ValueError("Window size mismatch")
    verify_images(out, report, log)
    return report


def provider(root):
    picker = root / "zenity"
    picker.write_text(CHOOSER)
    picker.chmod(0o700)
    for path, code in (("第一封", REEF), ("第二封", AXIOM)):
        (root / (path + ".infinity")).write_bytes(base64.urlsafe_b64decode(code + "=="))
    return dict(os.environ, INFINITY_DOCUMENT_TEST="1", INFINITY_DATA=str(root / "profile"),
                PATH=str(root) + os.pathsep + os.environ["PATH"])


def wait_for_picker(w, root):
    until = time.monotonic() + 10
    while not (root / "pending").exists():
        w.check()
        if time.monotonic() > until:
            raise RuntimeError("Picker did not start")
        time.sleep(.05)


def check(executable, folder):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        env = provider(root)
        app = subprocess.Popen([executable, "--window", "45", "--out", str(out)], env=env)
        try:
            w = Window(out, app=app)
            w.xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid).decode().splitlines()[-1]
            command("xdotool", "windowsize", "--sync", w.xid, "390", "720")
            w.tap(w.hit(*ROUTE[0], wide=False))
            close = w.hit(*ROUTE[1])
            w.tap(w.hit(*ROUTE[2]))
            wait_for_picker(w, root)
            w.tap(close)
            w.tap(w.hit(*ROUTE[3]))
            w.hit(*ROUTE[4])
            (root / "release").touch()
            w.wait("discarded", lambda line: STALE in line)
            command("xdotool", "windowsize", "--sync", w.xid, "410", "730")
            w.tap(w.hit(*ROUTE[5]))
            guest = w.wait("guest", lambda line: json.loads(line.split(GUEST, 1)[1]) if GUEST in line else None)
            w.hit(*ROUTE[6])
            if app.wait(timeout=60) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Incomplete window run")
            report = dict(chooser="controlled", guest=guest, pid=w.pid, steps=w.steps)
            (out / "documents.json").write_text(json.dumps(report, indent=2) + "\n")
            complete(out)
        finally:
            (root / "release").touch()
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)


if __name__ == "__main__":
    check(*sys.argv[1:])
