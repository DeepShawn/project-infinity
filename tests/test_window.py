"""Reject the observed Android failure even if a GPU worker printed success."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from tools.window_check import Target, confirm, healthy


class VerificationTests(unittest.TestCase):
    def test_minimum_android_requires_sdk_evidence_and_return_to_activity(self):
        with TemporaryDirectory() as directory:
            p = Path(directory)
            (p / "window.json").write_text('{"pid":"321","steps":[]}')
            (p / "logcat.txt").write_text("")
            (p / "sdk.txt").write_text("34\n")
            with self.assertRaisesRegex(RuntimeError, "API 26"):
                confirm(p, True, api26=True)
            (p / "sdk.txt").write_text("26\n")
            with self.assertRaisesRegex(RuntimeError, "background/foreground"):
                confirm(p, True, api26=True)
            (p / "logcat.txt").write_text("PROBE hidden\nPROBE shown\n")
            with self.assertRaisesRegex(RuntimeError, "window steps"):
                confirm(p, True, api26=True)

    def test_the_engine_marker_cannot_hide_an_unresponsive_game(self):
        # Sequence seen on the first 0.2 emulator run.
        log = ("[211.094] INFO SELFTEST PASSED\n"
               "E/ActivityManager: ANR in io.github.deepshawn.infinity.debug\n"
               "Reason: Input dispatching timed out")
        with self.assertRaisesRegex(RuntimeError, "ANR"):
            healthy(log, "2632", "2632")
        with self.assertRaisesRegex(RuntimeError, "process changed"):
            healthy("SELFTEST PASSED", "2632", "6579")
        with self.assertRaises(RuntimeError):
            healthy("SELFTEST PASSED", "", "")

    def test_only_observed_controls_inside_the_screen_are_targets(self):
        line = "I/RustStdoutStderr(123): [9.42] INFO PROBE hit home letter 146 46 1200 760"
        self.assertEqual(Target.find(line), Target("home", "letter", 146, 46, 1200, 760))
        self.assertIsNone(Target.find("第 128 帧，1.0 秒"))
        self.assertIsNone(Target.find("PROBE hidden"))
        with self.assertRaisesRegex(RuntimeError, "outside window"):
            Target.find(line.replace("146", "1200"))
        healthy(line, "12", "12")
