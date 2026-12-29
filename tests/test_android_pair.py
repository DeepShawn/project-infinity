"""Fixture tests for rejection paths. Live installation runs on Android CI."""
from copy import deepcopy
import json
from pathlib import Path
from subprocess import CalledProcessError
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import Mock

from tools.android_pair import LOCAL, confirm, debug_package, single_package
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
