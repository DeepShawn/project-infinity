"""Exercise native startup with a throwaway profile. Only stop the instances started here."""
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time
import tomllib

if __package__:
    from .paper_check import verify
else:
    from paper_check import verify


def read(data):
    version, *lines = data.splitlines()
    values = {}
    for line in lines:
        name, count = line.split()
        if name in values or name not in ("gl", "vulkan"):
            raise ValueError("Invalid driver record")
        values[name] = int(count)
    return version, values


def check(proof):
    """Recheck the six logs, all post-run driver records, and the fallback frame."""
    version = tomllib.loads((Path(__file__).resolve().parents[1] / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    records = {}
    for name, expected in [("quick-one", 0), ("quick-two", 0), ("cut-one", 1), ("cut-two", 2),
                           ("automatic", 2), ("explicit", 2)]:
        folder = proof / name
        log = (folder / "log.txt").read_text()
        current, counts = read((folder / "graphics.txt").read_text())
        reference = {"gl": 2}
        if expected:
            reference["vulkan"] = expected
        if current != version or reference != counts:
            raise ValueError(f"{name} startup state {current} {counts}")
        if "程序中断" in log or "不能用：" in log:
            raise ValueError(f"Unexpected driver failure in {name}")
        part = dict(version=version, counts=counts)
        if name.startswith("cut"):
            if (int((folder / "exit.txt").read_text()) != -signal.SIGKILL
                    or "第 1 帧，" not in log or "窗口：" in log or "PROBE paper" in log):
                raise ValueError("The early close was not reproduced")
        else:
            if int((folder / "exit.txt").read_text()):
                raise ValueError("Native process did not exit cleanly")
            if name == "automatic":
                part["paper"] = verify(folder, "linux-desktop")
            else:
                match = re.search(r"窗口：(\d+) 帧，.*?，Vulkan / ", log)
                if not match or not 0 < int(match[1]) < 120 or "PROBE paper" in log:
                    raise ValueError("The brief launch must use Vulkan and end before stability")
                part["frames"] = int(match[1])
        records[name] = part
    return records


def probe(binary, destination):
    destination.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory() as data:
        env = dict(os.environ, INFINITY_DATA=data)
        env.pop("INFINITY_GPU", None)
        record = Path(data) / "graphics.save"
        # Isolate the Vulkan path from the alternative OpenGL driver.
        version = tomllib.loads((Path(__file__).resolve().parents[1] / "Cargo.toml").read_text())["workspace"]["package"]["version"]
        record.write_text(f"{version}\ngl 2\n")
        for name in ["quick-one", "quick-two", "cut-one", "cut-two", "automatic", "explicit"]:
            folder = destination / name
            folder.mkdir()
            if name == "explicit":
                env["INFINITY_GPU"] = "vulkan"
            interrupt = name.startswith("cut")
            seconds = "75" if interrupt else "6" if name == "automatic" else "0.25"
            with (folder / "console.txt").open("wb") as fd:
                app = subprocess.Popen([binary, "--window", seconds, "--out", str(folder)], env=env,
                                       stdout=fd, stderr=subprocess.STDOUT)
                try:
                    if interrupt:
                        # Wait for a real frame. Stop only this temporary child,
                        # before the driver reaches the 120-frame stable mark.
                        limit = time.monotonic() + 70
                        while True:
                            if app.poll() is not None or time.monotonic() >= limit:
                                raise RuntimeError("No live render process")
                            if "第 1 帧，" in (folder / "console.txt").read_text(errors="replace"):
                                app.kill()
                                break
                            time.sleep(0.02)
                    status = app.wait(timeout=75)
                finally:
                    if app.poll() is None:
                        app.terminate()
                        app.wait(timeout=15)
            (folder / "exit.txt").write_text(str(status) + "\n")
            (folder / "graphics.txt").write_bytes(record.read_bytes())
            print(name, status, read(record.read_text()), flush=True)
    result = check(destination)
    (destination / "restarts.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    probe(sys.argv[1], Path(sys.argv[2]))
