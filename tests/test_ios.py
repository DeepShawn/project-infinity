"""The release guard must reject a truncated capture even if simctl timed out."""
from pathlib import Path
import struct
import tempfile
import unittest
import zlib

from tools.ios_check import BUNDLE, confirm_ios, screen


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


def fixture(payload=None):
    if payload is None:
        payload = zlib.compress(b'\0' * (301 * 300), 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 300, 300, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", payload) + chunk(b"IEND", b""))


class SimulatorCheckTests(unittest.TestCase):
    def test_rejects_partial_and_corrupt_images(self):
        image = fixture()
        self.assertEqual(screen(image), (300, 300))
        for damaged in (image[:-12], image[:-1], image[:900], image + b"x", image[:600] + b"x" + image[601:],
                        fixture(b"x" * 3600), fixture(zlib.compress(b"x" * 90000, 0))):
            with self.assertRaises(ValueError):
                screen(damaged)

    def test_requires_a_unique_live_app_and_a_frame_after_the_report(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "title.png").write_bytes(fixture())
            (root / "selftest").mkdir()
            (root / "selftest" / "report.md").write_text("全部通过。\n")
            process = root / "processes.txt"
            running = f"475\t0\tUIKitApplication:{BUNDLE}[1][rb-legacy]\n"
            console = root / "console.txt"
            passed = f"PROBE hit home letter\nSELFTEST PASSED\nPROBE after selftest 99\n{BUNDLE}: 475\n"
            console.write_text(passed)
            process.write_text(running)
            self.assertEqual(confirm_ios(root)["pid"], 475)
            for invalid in ("", running * 2, running.replace("475", "-"), running.replace("475", "476"),
                            running.replace(BUNDLE, BUNDLE + ".other")):
                process.write_text(invalid)
                with self.assertRaises(ValueError):
                    confirm_ios(root)
            process.write_text(running)
            for broken in (passed[:38], passed + "SELFTEST FAILED", passed.replace("99", "0"),
                           passed.replace("letter", "inbox")):
                console.write_text(broken)
                with self.assertRaises(ValueError):
                    confirm_ios(root)
