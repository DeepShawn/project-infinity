"""Optional Linux X11 regression for a late chooser after a file drop.

Use a private Xvfb server. The sender is a GTK window with an ordinary
text/uri-list drag source. Only the zenity chooser response is controlled.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from document_check import GUEST, ROUTE, STALE, Window, command, healthy, provider, wait_for_picker


def sender(root):
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gtk, Gdk

    def offer(widget, context, data, info, when):
        name = (root / "chosen").read_text()
        data.set_uris([(root / name).as_uri()])
        with (root / "delivered").open("a") as file:
            print(name, file=file)

    window = Gtk.Window(title="infinity-outgoing-file")
    window.set_decorated(False)
    window.set_default_size(230, 92)
    label = Gtk.Button(label="Drop .infinity")
    target = Gtk.TargetEntry.new("text/uri-list", 0, 0)
    label.drag_source_set(Gdk.ModifierType.BUTTON1_MASK, [target], Gdk.DragAction.COPY)
    label.connect("drag-data-get", offer)
    window.add(label)
    window.show_all()
    Gtk.main()


def drop(root, name):
    (root / "chosen").write_text(name)
    args = ["xdotool", "mousemove", 692, 356, "sleep", ".15", "mousedown", 1, "sleep", ".2"]
    for x in range(681, 248, -14):
        args += ["mousemove", x, 356, "sleep", ".024"]
    command(*args, "sleep", ".5", "mouseup", 1, "sleep", ".65")
    if name not in (root / "delivered").read_text().splitlines():
        raise RuntimeError("Source did not transfer the chosen URI")


def check(executable, folder):
    out = Path(folder).resolve()
    out.mkdir(parents=True, exist_ok=False)
    with TemporaryDirectory(prefix="xdnd-") as tmp:
        root = Path(tmp)
        env = provider(root)
        (root / "空信.infinity").write_bytes(b"truncated")
        app = subprocess.Popen([executable, "--window", "40", "--out", out], env=env)
        source = None
        try:
            w = Window(out, app=app)
            xid = command("xdotool", "search", "--sync", "--onlyvisible", "--pid", w.pid)
            w.xid = xid.decode().splitlines()[-1]
            command("xdotool", "windowmove", w.xid, 40, 5, "windowsize", "--sync", w.xid, 390, 720)
            w.tap(w.hit(*ROUTE[0], wide=False))
            w.hit(*ROUTE[1])
            w.tap(w.hit(*ROUTE[2]))
            wait_for_picker(w, root)
            env = dict(os.environ, GDK_BACKEND="x11", NO_AT_BRIDGE="1", GTK_USE_PORTAL="0",
                       GSETTINGS_BACKEND="memory", DBUS_SESSION_BUS_ADDRESS="disabled:")
            python = os.environ.get("INFINITY_GTK_PYTHON", sys.executable)
            # Report a missing optional dependency before waiting on the window.
            subprocess.run([python, "-c", "import gi; gi.require_version('Gtk', '3.0')"], check=True, env=env)
            source = subprocess.Popen([python, "-B", __file__, "--sender", root], env=env)
            wid = command("xdotool", "search", "--onlyvisible", "--sync", "--name", "^infinity-outgoing-file$")
            command("xdotool", "windowmove", wid.decode().splitlines()[-1], 585, 310)
            # The invalid drop keeps the inbox on the same screen. An old file
            # must not be delivered just because that new choice failed.
            drop(root, "空信.infinity")
            command("import", "-window", w.xid, out / "invalid.png")
            (root / "release").touch()
            w.wait("discarded", lambda line: STALE in line, 10)
            command("import", "-window", w.xid, out / "after.png")
            drop(root, "第二封.infinity")
            guest = w.wait("guest", lambda s: json.loads(s.split(GUEST, 1)[1]) if GUEST in s else None, 12)
            w.hit(*ROUTE[6])
            if app.wait(timeout=55) != 0 or not (out / "window.png").is_file():
                raise RuntimeError("Incomplete drop test")
            events = (root / "delivered").read_text().splitlines()
            log = (out / "log.txt").read_text()
            healthy(log, w.pid, w.pid)
            if (events != ["空信.infinity", "第二封.infinity"] or log.count(STALE) != 1
                    or log.count(GUEST) != 1 or guest != {"point": 21, "witness": 21}):
                raise ValueError("Unexpected guest or transfer")
            record = dict(dragged=events, chooser="controlled", stale=log.count(STALE), guest=guest, steps=w.steps)
            (out / "drops.json").write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n")
        finally:
            (root / "release").touch()
            for job in (app, source):
                if job and job.poll() is None:
                    job.terminate()
                    job.wait(timeout=10)


if __name__ == "__main__":
    if sys.argv[1] == "--sender":
        sender(Path(sys.argv[2]))
    else:
        check(*sys.argv[1:])
