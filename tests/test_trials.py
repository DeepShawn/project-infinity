"""Counterexamples for the experiment reports, independent of the runner."""
from copy import deepcopy
import hashlib
import json
from zipfile import ZipFile
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from tools.trials import TARGETS, bundle, device, golden, site

SHA = "602a1933" * 5
REF = {"tide": "b" * 16, "turns": "1" * 16}
ROWS = (f"| ✓ | ✓ | 四维旋转 `turns` | 31.3 | `{REF['turns']}` |\n"
        f"| ✓ | ✓ | 潮线 `tide` | 0.0 | `{REF['tide']}` |")
REPORT = (f"- 掌中无限 0.17.0（ios aarch64，34·{SHA}）\n"
          f"|---|---|---|---|---|\n{ROWS}\n\n"
          "**2/2 成立，2/2 逐位相同。**\n全部通过。\n")


class TrialTests(unittest.TestCase):
    def test_native_checks_identity_and_inventory_even_after_a_passing_footer(self):
        def run(text):
            return device(text, "ios", "0.17.0", SHA, REF)
        self.assertEqual(run(REPORT), 2)
        for wrong in (
            "全部通过。", REPORT + "失败", REPORT.replace(SHA, "f" * 40),
            REPORT.replace("0.17.0", "0.16.2"), REPORT.replace("ios", "linux"),
            REPORT.replace("aarch64", "x86_64"), REPORT.replace("2/2", "1/2"),
            REPORT.replace("✓", "✗"), REPORT.replace("tide", "new"),
            REPORT.replace(ROWS, ROWS.splitlines()[0]),
            REPORT.replace(ROWS, ROWS + "\n" + ROWS.splitlines()[1]),
            REPORT.replace(REF["tide"], REF["turns"]),
        ):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                run(wrong)

    def test_site_needs_every_named_trial_exactly_once(self):
        def run(data):
            return site(data, "0.17.0", SHA, REF)
        data = {"revision": SHA, "build": "0.17.0 · " + SHA[:7], "errors": [], "complete": True,
                "trials": [dict(id=k, hash=v, ok=True, same=True) for k, v in REF.items()]}
        self.assertEqual(run(data), 2)
        for key, value in (("ok", False), ("same", 1), ("hash", REF["turns"]), ("id", "turns")):
            wrong = deepcopy(data)
            wrong["trials"][0][key] = value
            with self.assertRaises(ValueError):
                run(wrong)
        for wrong in (dict(errors=["timeout"]), dict(complete=False),
                      dict(revision=SHA[:7]), dict(build="0.16.2 · " + SHA[:7]),
                      dict(trials=data["trials"][:1]), dict(trials=data["trials"]*2)):
            with self.assertRaises(ValueError):
                run(data | wrong)

    def test_golden_has_unique_ids_and_full_width_digests(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "tests").mkdir()
            p = root / "tests/golden.txt"
            source = "".join(f"{k} {v}\n" for k, v in REF.items())
            p.write_text(source)
            self.assertEqual(golden(root), REF)
            for raw in ["", source + source, "turns 001122\n", source + "tide 0123456789abcdef\n"]:
                p.write_text(raw)
                with self.assertRaises(ValueError):
                    golden(root)

    def test_bundle_checks_every_report_against_the_inventory(self):
        with TemporaryDirectory() as tmp:
            p = Path(tmp) / "native-evidence.zip"

            def archive(wrong):
                entries = {}
                with ZipFile(p, "w") as z:
                    for key, os_arch in TARGETS.items():
                        report = REPORT.replace("ios aarch64", os_arch).encode()
                        folder = "selftest/" if key in ("android", "ios") else ""
                        entries[f"proof-{key}/{folder}report.md"] = {
                            "bytes": len(report), "sha256": hashlib.sha256(report).hexdigest()}
                        z.writestr(key+".md", report + (b"\n" if key == wrong else b""))
                    meta = {"files": entries, "platform": "native", "version": "0.17.0", "commit": SHA}
                    z.writestr("release.json", json.dumps(meta))

            archive(None)
            self.assertEqual(bundle(p, "0.17.0", SHA, REF), {k: 2 for k in TARGETS})
            for target in TARGETS:
                archive(target)
                with self.subTest(target=target), self.assertRaisesRegex(ValueError, "校验值"):
                    bundle(p, "0.17.0", SHA, REF)
