"""Fixture tests for rejection paths. Live installation runs on Android CI."""
from copy import deepcopy
import json
from pathlib import Path
from subprocess import CalledProcessError, TimeoutExpired
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import Mock, patch

from tools.android_pair import LOCAL, confirm, debug_package, install, single_package
from tools.window_check import activity, android_pid, application, healthy


class PairedBuilds(TestCase):
    def setUp(self):
        self.name = LOCAL + ".r12345678901a2"
        base = dict(package=LOCAL, build=32000012, version="0.32.1-debug", label="掌中无限",
                    sha256="a"*64, certificate="b"*64, library="c"*64)
        self.report = dict(local=base, product=dict(base, package=self.name,
                           sha256="d"*64, certificate="e"*64, label="掌中无限 · 0.32.1 · 12.2"),
                           install=dict(old="10101", retained="10101", new="10102", marker=True, copied=False))

    def test_only_debug_identifiers_can_be_passed_to_adb(self):
        self.assertEqual(debug_package(LOCAL), LOCAL)
        self.assertEqual(activity(self.name), self.name + "/io.github.deepshawn.infinity.Game")
        for bad in (LOCAL[:-6], LOCAL+".r0a1", LOCAL+".r1a0", LOCAL+".r1a2 -W",
                    LOCAL+".r1a2\n", LOCAL+".r1a2:process", LOCAL+".r1a1;exit", ""):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                activity(bad)
        with self.assertRaises(RuntimeError):
            healthy("ANR in " + self.name, "2000", "2000", android=True)

    def test_manual_emulator_run_resolves_exactly_one_installed_apk(self):
        for package in (LOCAL, self.name):
            self.assertEqual(single_package(f"package:{package}\r\n"), package)
        for text in ["", f"package:{LOCAL}\npackage:{self.name}",
                     f"package:{self.name}:worker", f"package:{LOCAL}.test"]:
            with self.assertRaises(ValueError):
                single_package(text)
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root/"package.txt").write_text(self.name + "\n")
            self.assertEqual(application(root), self.name)
            (root/"pair.json").write_text(json.dumps(self.report))
            (root/"package.txt").write_text(LOCAL + "\n")
            with self.assertRaises(ValueError):
                application(root)

    def test_pid_probe_never_uses_the_sibling(self):
        err = CalledProcessError(255, ["pidof"])
        processes = f"PID ARGS\n11 {LOCAL}\n22 {self.name}\n42 {self.name}:service\n"
        shell = Mock(side_effect=[err, processes.encode()])
        self.assertEqual(android_pid(shell, self.name), ("22", "ps"))
        self.assertEqual(shell.call_args_list[0].args, ("pidof", self.name))
        with self.assertRaises(RuntimeError):
            android_pid(Mock(side_effect=[err, f"11 {LOCAL}".encode()]), self.name)

    def test_duplicate_identity_or_destroyed_files_fail_verification(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            self.assertEqual(application(root), LOCAL)
            (root/"pair.json").write_text(json.dumps(self.report))
            self.assertEqual(application(root), self.name)
        self.assertEqual(confirm(self.report), self.name)
        for group, name, wrong in [
            ("product", "package", LOCAL), ("product", "library", "f"*64),
            ("product", "sha256", "a"*64), ("product", "certificate", "b"*64),
            ("product", "build", 32000013), ("product", "label", "掌中无限"),
            ("install", "marker", False), ("install", "copied", True),
            ("install", "new", "10101"), ("install", "retained", "10103"),
            ("install", "new", "0")
        ]:
            altered = deepcopy(self.report)
            altered[group][name] = wrong
            with self.subTest(group=group, name=name), self.assertRaises(ValueError):
                confirm(altered)

    def install_pair(self, answers, check):
        with patch("tools.android_pair.sha", side_effect=["a"*64, "d"*64]), \
             patch("tools.android_pair.subprocess.check_output", check):
            check.side_effect = answers
            return install(Path("adb"), self.report, Path("standby.apk"), Path("public.apk"))

    @patch("tools.android_pair.time.sleep")
    def test_uid_rechecks_only_the_original_package_after_a_failed_read(self, sleep):
        uid = ["shell", "run-as", LOCAL, "id", "-u"]
        lost = CalledProcessError(255, uid)
        prefix = ["1", "", "Success", "10101", "", "Success"]
        finish = ["10101", "10102", "infinity-local-" + "a"*16, ""]
        check = Mock()
        start = iter(range(32))
        with patch("tools.android_pair.time.monotonic", side_effect=start):
            self.assertEqual(self.install_pair(prefix + [lost, lost] + finish, check), self.name)
        self.assertEqual(sleep.call_count, 2)
        args = [call.args[0][1:] for call in check.call_args_list]
        self.assertEqual(args[6:9], [uid]*3)
        self.assertEqual(args[9], ["shell", "run-as", self.name, "id", "-u"])
        self.assertEqual(sum(cmd[0] == "install" for cmd in args), 2)
        self.assertEqual(sum("touch" in cmd for cmd in args), 1)
        budgets = [c.kwargs["timeout"] for c in check.call_args_list[6:9]]
        self.assertTrue(120 >= budgets[0] > budgets[1] > budgets[2] > 0)
        self.assertEqual(confirm(self.report), self.name)

    @patch("tools.android_pair.time.sleep")
    def test_missing_uid_fails_closed(self, sleep):
        prefix = ["1", "", "Success"]
        for status, count in [(1, 1), (255, 3)]:
            check = Mock()
            lost = CalledProcessError(status, ["id"])
            with self.subTest(status=status), self.assertRaises(CalledProcessError):
                self.install_pair(prefix + [lost]*count, check)
            self.assertEqual(check.call_count, len(prefix) + count)
        for output in ("", "0", "10101\n10102"):
            check = Mock()
            with self.subTest(uid=output), self.assertRaises(ValueError):
                self.install_pair(prefix + [output], check)
            self.assertEqual(check.call_count, len(prefix)+1)

    def test_install_and_marker_writes_are_never_repeated(self):
        for prefix in (["1", ""], ["1", "", "Success", "10101"],
                       ["1", "", "Success", "10101", ""]):
            check = Mock()
            with self.subTest(call=len(prefix)), self.assertRaises(CalledProcessError):
                self.install_pair(prefix + [CalledProcessError(255, ["write"])], check)
            self.assertEqual(check.call_count, len(prefix)+1)

    @patch("tools.android_pair.time.sleep")
    def test_uid_deadline_includes_both_the_read_and_delay(self, sleep):
        for times in ([1, 1, 120.9], [1, 1, 3, 122]):
            check = Mock()
            with self.subTest(times=times), patch("tools.android_pair.time.monotonic", side_effect=times), \
                 self.assertRaises(TimeoutExpired):
                self.install_pair(["1", "", "Success", CalledProcessError(255, ["id"])], check)
            self.assertEqual(check.call_count, 4)

    @patch("tools.android_pair.time.sleep")
    def test_only_failed_directory_queries_repeat_and_the_marker_must_still_be_private(self, sleep):
        prefix = ["1", "", "Success", "10101", "", "Success", "10101", "10102"]
        lost = CalledProcessError(255, ["ls"])
        marker = "infinity-local-" + "a"*16
        for index, package in [(0, LOCAL), (1, self.name)]:
            check = Mock()
            reads = [marker, ""]
            reads.insert(index, lost)
            self.assertEqual(self.install_pair(prefix + reads, check), self.name)
            i = len(prefix) + index
            for c in check.call_args_list[i:i+2]:
                self.assertEqual(c.args[0][1:], ["shell", "run-as", package, "ls", "-1"])
            self.assertEqual(check.call_count, len(prefix) + 3)
            self.assertEqual(sum("touch" in c.args[0] for c in check.call_args_list), 1)
        for wrong in (["", ""], [marker, marker]):
            with self.assertRaisesRegex(ValueError, "lost or merged storage"):
                self.install_pair(prefix + [lost] + wrong, Mock())
        check = Mock()
        with self.assertRaises(CalledProcessError):
            self.install_pair(prefix + [marker, lost, lost, lost], check)
        self.assertEqual(check.call_count, len(prefix) + 4)
