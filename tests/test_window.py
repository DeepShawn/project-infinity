"""Reject the observed Android failure even if a GPU worker printed success."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock
from subprocess import CalledProcessError

from tools.window_check import ANDROID, Target, android_pid, confirm, healthy


class VerificationTests(unittest.TestCase):
    def test_live_pid_alone_cannot_certify_an_old_foreground_event(self):
        hit = "I/RustStdoutStderr( 3202): [ 13.772] INFO  PROBE hit letter send-star 540 1746 1080 2400"
        healthy(hit, "3202", "3202")
        for event in ("PROBE hidden", "PROBE shown", "PROBE hit home letter 1 2 3 4"):
            with self.assertRaisesRegex(RuntimeError, "different process"):
                healthy(hit + "\nI/RustStdoutStderr(9908): INFO  " + event, "3202", "3202")

    def test_logcat_attributes_only_an_unambiguous_foreign_exception(self):
        # Observed before opening the Android 8 window, game PID 3084.
        fatal = "E/AndroidRuntime( 3323): FATAL EXCEPTION: AsyncTask #1\n"
        owner = "E/AndroidRuntime( 3323): Process: com.google.android.apps.messaging:rcs, PID: 3323\n"
        game = "I/RustStdoutStderr( 3084): INFO PROBE shown\n"
        foreign = fatal + owner
        healthy(game + foreign * 2, "3084", "3084", android=True)
        with self.assertRaisesRegex(RuntimeError, "FATAL EXCEPTION"):
            healthy(foreign, "3084", "3084")  # No Android exemption on desktop.
        for broken in (
            fatal, fatal + owner[:-3], fatal + owner.replace("PID: 3323", "PID: 3084"),
            fatal + owner.replace("( 3323)", "( 3322)"), fatal + fatal + owner,
            fatal + "unrelated output\n" + owner, "FATAL EXCEPTION\n" + owner,
            foreign.replace("3323", "3084"), foreign.replace("3323", "03084"),
            *(fatal + owner.replace("com.google.android.apps.messaging:rcs", package)
              for package in (ANDROID, ANDROID + ":service", "io.github.deepshawn.infinity")),
            "Fatal signal 11", "ANR in " + ANDROID, "程序中断", "图形错误",
        ):
            with self.subTest(broken=broken), self.assertRaisesRegex(RuntimeError, "Unhealthy"):
                healthy(game + foreign + broken, "3084", "3084", android=True)
        with self.assertRaisesRegex(RuntimeError, "changed"):
            healthy(game + foreign, "3084", "3210", android=True)
        with self.assertRaisesRegex(RuntimeError, "different process"):
            healthy(foreign + game.replace("3084", "3323"), "3084", "3084", android=True)

    def test_pidof_255_requires_an_independent_exact_pid(self):
        failure = CalledProcessError(255, ["pidof"])
        listing = f"PID ARGS\n38 {ANDROID}:service\n3202 {ANDROID}\n"
        shell = Mock(side_effect=[failure, listing.encode()])
        self.assertEqual(android_pid(shell), ("3202", "ps"))
        shell.assert_called_with("ps", "-A", "-o", "PID,ARGS")
        self.assertEqual(android_pid(Mock(return_value=b"3202\n")), ("3202", "pidof"))
        for raw in ("", f"3202 {ANDROID}.copy", f"3202 {ANDROID}:service", listing + f"11 {ANDROID}"):
            with self.assertRaisesRegex(RuntimeError, "unique"):
                android_pid(Mock(side_effect=[failure, raw.encode()]))
        changed, _ = android_pid(Mock(side_effect=[failure, f"44 {ANDROID}".encode()]))
        with self.assertRaisesRegex(RuntimeError, "changed"):
            healthy("", "3202", changed)
        with self.assertRaises(CalledProcessError):
            android_pid(Mock(side_effect=CalledProcessError(1, ["pidof"])))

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
        healthy(line, "123", "123")
        with self.assertRaisesRegex(RuntimeError, "different process"):
            healthy(line, "12", "12")
