"""The release gate should reject a blank frame or stale process."""
from tempfile import TemporaryDirectory
import unittest
import subprocess
from unittest.mock import call, patch
from pathlib import Path

from tools.ios_check import BUNDLE, live_pid
from tools.paper_check import start_paper, readings, verify


class Paper(unittest.TestCase):
    record = "PROBE paper 30 400 710 400 710 56800 540 36"

    @patch("tools.paper_check.command", return_value=b"1\r\n")
    def test_second_process_preserves_the_hardware_letter_before_replaying(self, adb):
        app = "io.github.deepshawn.infinity.debug.r7a2"
        start_paper("adb", app)
        self.assertEqual(adb.call_args_list, [
            call("adb", "shell", "getprop", "ro.kernel.qemu"),
            call("adb", "shell", "am", "force-stop", app),
            call("adb", "shell", "am", "start", "-W", "-n",
                 app + "/io.github.deepshawn.infinity.Game",
                 "--ez", "paper", "true", "--ez", "survey", "true"),
        ])

    @patch("tools.paper_check.command", return_value=b"")
    def test_letter_isolation_refuses_release_or_physical_device(self, adb):
        with self.assertRaises(ValueError):
            start_paper("adb", "io.github.deepshawn.infinity")
        adb.assert_not_called()
        with self.assertRaisesRegex(RuntimeError, "emulator"):
            start_paper("adb", "io.github.deepshawn.infinity.debug")
        adb.assert_called_once_with("adb", "shell", "getprop", "ro.kernel.qemu")

    @patch("tools.paper_check.command")
    def test_only_the_emulator_query_may_be_retried(self, adb):
        check = ("adb", "shell", "getprop", "ro.kernel.qemu")
        app = "io.github.deepshawn.infinity.debug"
        lost = subprocess.CalledProcessError(255, check)
        adb.side_effect = [lost, lost, b"1\n", b"", b""]
        start_paper("adb", app)
        self.assertEqual([c.args for c in adb.call_args_list[:3]], [check] * 3)
        self.assertLess(adb.call_args_list[1].kwargs["timeout"], 45)
        self.assertLess(adb.call_args_list[2].kwargs["timeout"],
                        adb.call_args_list[1].kwargs["timeout"])
        self.assertEqual([c.args[3] for c in adb.call_args_list[3:]], ["force-stop", "start"])

    @patch("tools.paper_check.command")
    def test_query_transport_failure_never_substitutes_a_device_identity(self, adb):
        check = ("adb", "shell", "getprop", "ro.kernel.qemu")
        app = "io.github.deepshawn.infinity.debug"
        lost = subprocess.CalledProcessError(255, check)
        for result, error, n in [([lost, b"0"], RuntimeError, 2),
                                 ([lost] * 3, subprocess.CalledProcessError, 3),
                                 ([subprocess.CalledProcessError(1, check)], subprocess.CalledProcessError, 1)]:
            with self.subTest(n=n):
                adb.reset_mock()
                adb.side_effect = result
                with self.assertRaises(error):
                    start_paper("adb", app)
                self.assertEqual([c.args for c in adb.call_args_list], [check] * n)

    @patch("tools.paper_check.command")
    def test_a_failed_emulator_launch_is_never_reissued(self, adb):
        app = "io.github.deepshawn.infinity.debug"
        adb.side_effect = [b"1", b"", subprocess.CalledProcessError(255, "am start")]
        with self.assertRaises(subprocess.CalledProcessError):
            start_paper("adb", app)
        self.assertEqual(adb.call_count, 3)

    @patch("tools.paper_check.time.monotonic", side_effect=[0., 44.95])
    @patch("tools.paper_check.command")
    def test_rechecking_respects_the_original_deadline(self, adb, _):
        adb.side_effect = subprocess.CalledProcessError(255, "getprop")
        with self.assertRaises(subprocess.CalledProcessError):
            start_paper("adb", "io.github.deepshawn.infinity.debug")
        self.assertEqual(adb.call_count, 1)

    def test_cpu_window_sampling_uses_actual_buffer_geometry(self):
        row, = readings("[1.2] INFO  " + self.record + "\n")
        self.assertEqual(row, dict(frames=30, canvas=[400, 710], surface=[400, 710],
                                   samples=56800, bright=540, colours=36))
        small, = readings("PROBE paper 18 480 270 1920 1080 64800 440 10")
        self.assertEqual(small["canvas"], [480, 270])
        self.assertEqual(small["surface"], [1920, 1080])

    def test_flat_incomplete_or_unsubmitted_frames_do_not_count(self):
        for line in ("", "PROBE hit home letter", self.record[:-3],
                     self.record + "\n无法提交本地画面", self.record.replace("540", "56800"),
                     self.record.replace("540", "0"), self.record.replace("36", "1"),
                     self.record.replace("56800", "56801"), self.record.replace("30", "7")):
            with self.subTest(line=line), self.assertRaises(ValueError):
                readings(line)

    def test_pose_cannot_change_between_canvas_and_surface(self):
        for line in (self.record.replace("400 710", "398 530", 1),
                     self.record.replace("400 710", "710 400", 1),
                     "PROBE paper 8 960 540 1920 1080 64800 440 10",
                     "PROBE paper 9 1602 120 3204 240 64080 500 20",
                     "PROBE paper 9 0 710 0 710 0 440 10"):
            with self.subTest(line=line), self.assertRaises(ValueError):
                readings(line)

    def test_title_or_saved_frame_alone_do_not_prove_a_native_window(self):
        with TemporaryDirectory() as directory:
            p = Path(directory)
            (p / "log.txt").write_text("PROBE hit home letter\nsoftbuffer / CPU\n")
            (p / "window.png").write_bytes(b"truncated")
            with self.assertRaisesRegex(ValueError, "读回"):
                verify(p, "windows-x64")
            (p / "log.txt").write_text(self.record + "\n")
            with self.assertRaisesRegex(ValueError, "截图"):
                verify(p, "macos-arm64")

    def test_simulator_process_must_match_the_console(self):
        process = "11\t0\tUIKitApplication:" + BUNDLE + "[32]\n"
        self.assertEqual(live_pid(BUNDLE + ": 11\n", process), 11)
        with self.assertRaises(ValueError):
            live_pid(BUNDLE + ": 9\n", process)
        with self.assertRaises(ValueError):
            live_pid("", process + process)
