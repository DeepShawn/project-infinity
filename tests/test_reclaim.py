"""Read the retained ten-minute measurements and exercise their accounting."""
from pathlib import Path
import json
import unittest

from benchmarks.reclaim import summarize


class ReclaimTests(unittest.TestCase):
    folder = Path(__file__).resolve().parents[1] / "docs/benchmark/reclaim-0.22.1"

    def setUp(self):
        self.data = json.loads((self.folder / "measurements.json").read_bytes())

    def test_reproduce_the_published_totals(self):
        receipt = summarize(self.data)
        reference = json.loads((self.folder / "totals.json").read_bytes())
        self.assertEqual(receipt, reference)
        self.assertTrue(all(row[-2:] == [565248, 8] for row in receipt["lens"]))
        # An observation of a quiet but live texture belongs in the table too.
        self.assertIn([17, 18, 79, 565248, 100], receipt["followingWeb"])
        self.assertEqual(self.data["marks"][18]["lensBytes"], 0)

    def test_reject_missing_or_partially_recorded_runs(self):
        mark = self.data["marks"][4]
        run = self.data["sessions"]["endurance"]
        for obj, key, bad in [
            (self.data, "quick", True), (run, "state", "stopped"),
            (run, "elapsed", 6000), (mark, "lensWidth", 360),
            (mark, "lensHeight", True), (mark, "lensBytes", 565249),
            (mark, "lensIdle", 120), (mark, "lensIdle", 1),
            (mark, "width", 201), (mark, "frames", 1), (mark, "fps", 1000),
        ]:
            old = obj[key]
            obj[key] = bad
            with self.subTest(key=key, value=bad), self.assertRaises(ValueError):
                summarize(self.data)
            obj[key] = old
