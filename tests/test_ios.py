"""The release guard must reject a truncated capture even if simctl timed out."""
from pathlib import Path
import struct
import tempfile
import unittest
import zlib

from tools.ios_check import BUNDLE, confirm_ios, installation, screen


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


class InstallationTests(unittest.TestCase):
    def setUp(self):
        import plistlib
        from shutil import copytree
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.built = Path(tmp.name) / "built.app"
        self.inside = Path(tmp.name) / "installed.app"
        self.built.mkdir()
        self.info = dict(CFBundleIdentifier=BUNDLE, CFBundleExecutable="Infinity",
                         CFBundleShortVersionString="1.2.3", CFBundleVersion="101")
        (self.built / "Info.plist").write_bytes(plistlib.dumps(self.info))
        for name in ("Infinity", "Infinity.debug.dylib"):
            (self.built / name).write_bytes(name.encode())
        copytree(self.built, self.inside)

    def test_installed_debug_code_must_come_from_the_current_build(self):
        evidence = installation(self.built, self.inside)
        self.assertEqual(set(evidence["files"]), {"Infinity", "Infinity.debug.dylib"})
        for name in evidence["files"]:
            path = self.inside / name
            data = path.read_bytes()
            path.write_bytes(data[::-1])
            with self.assertRaises(ValueError):
                installation(self.built, self.inside)
            path.write_bytes(data)
        (self.inside / "Infinity.debug.dylib").unlink()
        with self.assertRaises(ValueError):
            installation(self.built, self.inside)

    def test_only_an_independent_app_container_can_confirm_installation(self):
        import plistlib
        with self.assertRaises(ValueError):
            installation(self.built, self.built)
        for k in self.info:
            (self.inside / "Info.plist").write_bytes(plistlib.dumps(dict(self.info, **{k:"wrong"})))
            with self.assertRaises(ValueError):
                installation(self.built, self.inside)
        (self.inside / "Info.plist").write_bytes((self.built / "Info.plist").read_bytes())
        p = self.inside / "Infinity"
        p.unlink()
        p.symlink_to(self.built / "Infinity")
        with self.assertRaises(ValueError):
            installation(self.built, self.inside)
