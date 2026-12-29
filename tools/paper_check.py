"""Validate CPU presentation *after* a successful native present, and the OS window."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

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


def isolate_letter(adb, app):
    """Keep the first run's spark. A second Android process shares the first one's files."""
    debug_package(app)
    if command(adb, "shell", "getprop", "ro.kernel.qemu").strip() != b"1":
        raise RuntimeError("Only isolate the test letter on an emulator")
    command(adb, "shell", "am", "force-stop", app)
    # A fresh test AVD is discarded after this pair. Never clear the package,
    # replace an earlier backup or touch the other saves or graphics history.
    run = (adb, "shell", "run-as", app)
    command(*run, "mkdir", "files/hardware-proof")
    command(*run, "mv", "files/courier.save", "files/hardware-proof/courier.save")


def android_run(proof, adb):
    """Run a second debuggable Activity, keeping the hardware evidence separate."""
    app = application(proof)
    out = proof / "paper"
    out.mkdir()
    (out / "package.txt").write_text(app + "\n")
    (out / "sdk.txt").write_bytes((proof / "sdk.txt").read_bytes())
    isolate_letter(adb, app)
    command(adb, "shell", "am", "start", "-W", "-n", activity(app),
            "--ez", "paper", "true", "--ez", "survey", "true")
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
