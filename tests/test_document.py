"""The desktop test must observe cancellation before accepting the new guest."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from tools.evidence import reexport

from tools.document_check import GUEST, ROUTE, STALE, validate, validate_bridges


def example():
    steps = [dict(name=n, screen=s, control=c, x=i, y=4, width=390 if i < 5 else 410,
                  height=720 if i < 5 else 730) for i, (n, s, c) in enumerate(ROUTE)]
    record = {"steps": steps, "chooser": "controlled", "guest": {"point": 21, "witness": 21}}
    targets = ["PROBE hit {screen} {control} {x} {y} {width} {height}".format(**s) for s in steps]
    return record, targets[:5] + [STALE, targets[5], GUEST + json.dumps(record["guest"]), targets[6]]


class Reexport(unittest.TestCase):
    def test_clock_and_both_inputs_are_bound_to_the_same_journey(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / "travel" / "reexport.json"
            (path.parent / "native").mkdir(parents=True)
            doc = path.parent / "round-trip.json"
            proof = {"pass": 15, "chunks": 9, "played": [13.1, 14.2]}
            a = path.parent / "native" / "infinity-journey.infinity"
            b = path.parent / "reexport.infinity"
            for key, name in (("before", a), ("after", b)):
                blob = "∞P".encode() + b"\x01" + key.encode()
                blob += bytes(13)
                name.write_bytes(blob)
                proof[key] = {"bytes": len(blob), "sha256": hashlib.sha256(blob).hexdigest()}
            path.write_text(json.dumps(proof))
            with self.assertRaisesRegex(ValueError, "本次往返"):
                reexport(root, root)
            doc.touch()
            self.assertIn("9 个块", reexport(root, root)[1])
            self.assertEqual(json.loads((root / path.name).read_text()), proof)
            for key, val in [("pass", 14), ("chunks", 8), ("played", [0]), ("played", [14, 13]),
                             ("played", [0, float("nan")]), ("before", proof["after"]), ("after", None)]:
                path.write_text(json.dumps({**proof, key: val}))
                with self.subTest(key=key, bad=val), self.assertRaises(ValueError):
                    reexport(root, root)
            path.write_text(json.dumps(proof))
            for f in (a, b):
                body = f.read_bytes()
                f.write_bytes(body[:-1] + b"x")
                with self.assertRaisesRegex(ValueError, "摘要"):
                    reexport(root, root)
                f.unlink()
                with self.assertRaisesRegex(ValueError, "缺少重打包文件"):
                    reexport(root, root)
                f.write_bytes(body)


class Bridges(unittest.TestCase):
    def test_native_reports_require_both_callers_and_each_bounded_read(self):
        sizes = [0, 1, 127, 129, 65535, 65536, 65537, 193719, 67108864, 67108865, 134217728]
        lines = ["Java heap limit 16777216"]
        lines.extend(f"Input {n}, consumed {min(n, 67108865)}, reused 65536" for n in sizes)
        lines += ["JNI cancelled at 0 and 131072 bytes, delivered exactly two intact files",
                  "C ABI passed a UTF-8 path twice, discarded stale and replayed visits, rejected four invalid inputs"]
        log = "\n".join(lines) + "\n"
        self.assertEqual(validate_bridges(log), 16 << 20)
        for i in range(len(lines)):
            with self.subTest(missing=i), self.assertRaises(ValueError):
                validate_bridges("\n".join(lines[:i] + lines[i+1:]))
            with self.subTest(corrupt=i), self.assertRaises(ValueError):
                validate_bridges(log.replace(lines[i], "invalid"))
        for a, b in [("16777216", "16777217"), ("consumed 67108865", "consumed 67108864"),
                     ("reused 65536", "reused 67108864"), ("131072", "262144")]:
            with self.subTest(changed=a), self.assertRaises(ValueError):
                validate_bridges(log.replace(a, b))
        with self.assertRaises(ValueError):
            validate_bridges(log + lines[-1])


class Receipt(unittest.TestCase):
    def test_each_observation_is_needed_in_the_right_order(self):
        report, lines = example()
        validate(report, "\n".join(lines))
        for i in range(len(lines)):
            with self.subTest(missing=i), self.assertRaises(ValueError):
                validate(report, "\n".join(lines[:i]+lines[i+1:]))
            j = (i+1) % len(lines)
            reversed_pair = lines.copy()
            reversed_pair[i], reversed_pair[j] = lines[j], lines[i]
            with self.subTest(swapped=i), self.assertRaises(ValueError):
                validate(report, "\n".join(reversed_pair))
        for repeated in (STALE, lines[-2]):
            with self.subTest(repeated=repeated), self.assertRaises(ValueError):
                validate(report, "\n".join(lines+[repeated]))

    def test_a_stale_guest_changed_observation_or_real_picker_claim_fails(self):
        report, lines = example()
        log = "\n".join(lines)
        for field, value in (
            ("chooser", "real"),
            ("guest", {"point": 21, "witness": 20}),
            ("steps", report["steps"][1:]),
        ):
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate({**report, field:value}, log)
        mismatch = deepcopy(report)
        mismatch["steps"][3]["x"] += 1
        with self.assertRaises(ValueError):
            validate(mismatch, log)
        with self.assertRaises(ValueError):
            validate(report, log.replace('"point": 21', '"point": 19'))
