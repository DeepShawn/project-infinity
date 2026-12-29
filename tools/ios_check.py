"""Check the simulator's actual PNG, live process and app's console, without Xcode dependencies."""
import hashlib
import json
from pathlib import Path
import re
import struct
import sys
import zlib


BUNDLE = "io.github.deepshawn.infinity"


def installation(built, installed):
    """A timed-out install can be recovered only with the exact simulator code."""
    import plistlib

    if built.resolve() == installed.resolve():
        raise ValueError("模拟器安装位置指向构建目录")

    def read(root):
        with (root / "Info.plist").open("rb") as f:
            info = plistlib.load(f)
        if info["CFBundleIdentifier"] != BUNDLE or info["CFBundleExecutable"] != "Infinity":
            raise ValueError("模拟器应用标识不符")
        result = dict(version=info["CFBundleShortVersionString"], build=info["CFBundleVersion"])
        # In recent Xcode versions the launcher may delegate to a debug dylib.
        files = [root / "Infinity", *sorted(root.glob("*.dylib"))]
        result["files"] = {}
        for p in files:
            if p.is_symlink() or not p.is_file() or not p.stat().st_size:
                raise ValueError("模拟器可执行文件不完整")
            h = hashlib.sha256()
            with p.open("rb") as f:
                for buf in iter(lambda: f.read(1 << 20), b""):
                    h.update(buf)
            result["files"][p.name] = h.hexdigest()
        return result

    reference = read(built)
    if read(installed) != reference:
        raise ValueError("模拟器中的构建或代码不同")
    return reference


def screen(png):
    # A busy Mac can write the image but stall while simctl closes the connection.
    # Only accept a complete image from this invocation. Check every chunk including IEND.
    if not png.startswith(b"\x89PNG\r\n\x1a\n") or not 1024 <= len(png) <= 64 << 20:
        raise ValueError("缺少模拟器截图")
    i, size, data = 8, None, bytearray()
    row = 0
    while i + 12 <= len(png):
        length, name = struct.unpack_from(">I4s", png, i)
        end = i + 8 + length
        if end + 4 > len(png) or zlib.crc32(png[i+4:end]) != struct.unpack_from(">I", png, end)[0]:
            raise ValueError("模拟器截图缺失或校验不符")
        if name == b"IHDR":
            if i != 8 or length != 13:
                raise ValueError("截图头部异常")
            size = struct.unpack_from(">II", png, i + 8)
            bits, color, compression, filt, interlace = png[i+16:i+21]
            channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color)
            if not channels or bits not in (1, 2, 4, 8, 16) or compression or filt or interlace:
                raise ValueError("不支持的模拟器截图格式")
            row = 1 + (size[0] * bits * channels + 7) // 8
            if row * size[1] > 96 << 20:
                raise ValueError("模拟器截图超出上限")
        if name == b"IDAT" and length:
            data.extend(png[i+8:end])
        if name == b"IEND":
            if length == 0 and end + 4 == len(png) and size and min(size) >= 300 and data:
                stream = zlib.decompressobj()
                try:
                    pixels = stream.decompress(data, row * size[1] + 1)
                except zlib.error as e:
                    raise ValueError("模拟器截图数据损坏") from e
                if (not stream.eof or stream.unused_data or len(pixels) != row * size[1]
                        or max(pixels[::row]) > 4):
                    raise ValueError("模拟器截图行数据异常")
                return size
            break
        i = end + 4
    raise ValueError("模拟器截图不完整")


def live_pid(console, processes):
    ids = re.findall(r"^([1-9]\d*)\s+\S+\s+(?:UIKitApplication:)?"
                     + re.escape(BUNDLE) + r"(?:\[|$)", processes, re.M)
    if len(ids) != 1:
        raise ValueError("模拟器中没有唯一活动游戏进程")
    launched = re.findall(r"^" + re.escape(BUNDLE) + r": (\d+)\s*$", console, re.M)
    if launched and launched != ids:
        raise ValueError("模拟器进程已改变")
    return int(ids[0])


def confirm_ios(folder):
    png = (folder / "title.png").read_bytes()
    width, height = screen(png)
    console = (folder / "console.txt").read_text(errors="replace")
    if "SELFTEST FAILED" in console or "程序中断" in console or not re.search(
            r"PROBE hit home letter\b.*?SELFTEST PASSED.*?PROBE after selftest [1-9]\d*", console, re.S):
        raise ValueError("未证实自检后继续显示画面")
    pid = live_pid(console, (folder / "processes.txt").read_text())
    report = folder / "selftest" / "report.md"
    if not report.is_file() or not report.read_text().strip().endswith("全部通过。"):
        raise ValueError("模拟器自检报告缺失或失败")
    return dict(width=width, height=height, pid=pid, sha256=hashlib.sha256(png).hexdigest())


if __name__ == "__main__":
    print(json.dumps(confirm_ios(Path(sys.argv[1])), indent=2))
