"""Validate CPU presentation *after* a successful native present, and the OS window."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import time

if __package__:
    from .ios_check import screen, live_pid
    from .window_check import Window, activity, application, command, confirm, ERROR, debug_package
else:
    from ios_check import screen, live_pid
    from window_check import Window, activity, application, command, confirm, ERROR, debug_package


def readings(text):
    if "无法提交本地画面" in text or "程序中断" in text or "SELFTEST FAILED" in text:
        raise ValueError("本地画面提交失败")
    data = []
    for line in text.splitlines():
        if "PROBE paper " not in line:
            continue
        fields = line.split("PROBE paper ", 1)[1].split()
        if len(fields) != 8 or not all(re.fullmatch("[0-9]{1,9}", s) for s in fields):
            raise ValueError("原生画面记录不完整")
        frames, x, y, w, h, n, light, colours = map(int, fields)
        pixels = w * h
        stride = (pixels + 65535) // 65536
        if not (frames >= 8 and 0 < x <= w <= 16384 and 0 < y <= h <= 16384
                and x * y <= 512000 and max(x, y) <= 1601
                and abs(w * y - h * x) <= w + h and pixels <= 16777216
                and n == (pixels + stride - 1) // stride and 30 <= light < n
                and 8 <= colours <= min(n, 4096)):
            raise ValueError("原生画面比例、像素或颜色异常")
        data.append(dict(frames=frames, canvas=[x, y], surface=[w, h],
                         samples=n, bright=light, colours=colours))
    if not data:
        raise ValueError("没有原生画面读回")
    return data


def verify(folder, target):
    """Return repeatable facts. An in-game image alone cannot verify mobile presentation."""
    android, ios = target == "android-26", target == "ios"
    logfile = "console.txt" if ios else "logcat.txt" if android else "log.txt"
    log = (folder / logfile).read_text(errors="replace")
    sample = readings(log)
    state = dict(target=target, readings=sample)
    if target == "linux-x64" or android:
        confirm(folder, android, api26=android)
        record = json.loads((folder / "window.json").read_bytes())
        if android and (application(folder.parent) != record["package"]
                        or record["pid"] == json.loads((folder.parent / "window.json").read_bytes())["pid"]):
            raise ValueError("Android 调试包或独立进程不符")
        state.update(pid=record["pid"], screens=[s["sha256"] for s in record["steps"]])
        sizes = {(s["width"], s["height"]) for s in record["steps"]}
        if not sizes.issubset({tuple(s["surface"]) for s in sample}):
            raise ValueError("窗口尺寸和实际提交的缓冲区不一致")
    if not android:
        png = (folder / ("title.png" if ios else "window.png")).read_bytes()
        size = list(screen(png))
        state.update(size=size, sha256=hashlib.sha256(png).hexdigest())
        if ios:
            pid = live_pid(log, (folder / "processes.txt").read_text())
            if (pid == json.loads((folder.parent / "window.json").read_bytes())["pid"]
                    or "PROBE hit home letter" not in log
                    or not any(p["surface"] == size for p in sample)):
                raise ValueError("iOS 软件窗口、进程或尺寸不符")
            state.update(pid=pid)
        else:
            if ERROR.search(log):
                raise ValueError("软件绘制期间窗口异常")
            if ("softbuffer / CPU" not in log or not any(p["canvas"] == size for p in sample)
                    or "PROBE hit home letter" not in log):
                raise ValueError("桌面原生后端、标题或尺寸不符")
    return state


def require_emulator(adb):
    """Re-read only a failed property query, within its original 45 s budget."""
    query = (adb, "shell", "getprop", "ro.kernel.qemu")
    deadline = time.monotonic() + 45
    for attempt in range(3):
        try:
            if not attempt:
                identity = command(*query)
            else:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise subprocess.TimeoutExpired(query, 45)
                identity = command(*query, timeout=remaining)
        except subprocess.CalledProcessError as error:
            if error.returncode != 255 or attempt == 2:
                raise
            delay = 0.25 * (attempt + 1)
            if time.monotonic() + delay >= deadline:
                raise
            print("Emulator property query exited 255, checking again", file=sys.stderr)
            time.sleep(delay)
            continue
        if identity.strip() != b"1":
            raise RuntimeError("Only start a test session on an emulator")
        return


def start_paper(adb, app):
    """The debuggable survey picks its own storage before opening the window."""
    debug_package(app)
    require_emulator(adb)
    command(adb, "shell", "am", "force-stop", app)
    command(adb, "shell", "am", "start", "-W", "-n", activity(app),
            "--ez", "paper", "true", "--ez", "survey", "true")


def android_run(proof, adb):
    """Run a second debuggable Activity, keeping the hardware evidence separate."""
    app = application(proof)
    out = proof / "paper"
    out.mkdir()
    (out / "package.txt").write_text(app + "\n")
    (out / "sdk.txt").write_bytes((proof / "sdk.txt").read_bytes())
    start_paper(adb, app)
    window = Window(out, adb=adb)
    # Include buffered start-up messages only from the new Activity process.
    with (out / "logcat.txt").open("wb") as log:
        process = subprocess.Popen([adb, "logcat", "--pid=" + window.pid, "-v", "brief",
                                    "RustStdoutStderr:V", "AndroidRuntime:E", "DEBUG:F", "*:S"],
                                   stdout=log)
        try:
            window.play(api26=True)
            window.check()
            if process.poll() is not None:
                raise RuntimeError("Android log stream stopped")
        finally:
            process.terminate()
            process.wait(timeout=20)
    return verify(out, "android-26")


if __name__ == "__main__":
    kind, root, *rest = sys.argv[1:]
    if kind == "start-android":
        result = android_run(Path(root), *rest)
    else:
        result = verify(Path(root), kind)
    print(json.dumps(result, indent=2))
