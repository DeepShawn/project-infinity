"""Negative controls for independently verified four-dimensional sound records."""
import io
import unittest
from fractions import Fraction as Q

from benchmarks.sonar import branch, check, reference, tick


class TestSonar(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = [" ".join(map(str, row)) + "\n" for row in reference()]

    def test_windows_masks_and_nearest_tick(self):
        receipt = check(io.StringIO("".join(self.rows)))
        self.assertEqual(receipt["lines"], 520)
        fields = receipt["fields"]
        self.assertEqual(sum(i["samples"] for i in fields), 2044)
        self.assertEqual(sum(i["subsets"] for i in fields), 248)
        self.assertEqual([i["misses"] for i in fields], [0, 0, 108, 108])
        self.assertEqual([i["best"] for i in fields], [25, 81, 53, 81])
        self.assertEqual([len(i["winning"]) for i in fields], [4, 16, 0, 1])
        self.assertEqual(fields[-1]["winning"], [192])
        self.assertEqual(sum(i["unique_records"] for i in fields), 1477)
        self.assertEqual(tick(Q(64)), 93)
        with self.assertRaises(ValueError):
            tick(Q(343, 8000)**2)

    def test_scaled_portal_uses_piecewise_distances(self):
        ear = (0, 0, 0, 0)
        # Axial travel is 6 + 4, independent of the 2:1 scale.
        for side in (-1, 1):
            self.assertEqual(branch(ear, ear, side, True), 100)
        self.assertEqual(branch((0, 0, 0, 1), ear, 1, True), 81)
        self.assertEqual(branch((0, 0, 1, 0), ear, 1, False), 81)
        self.assertIsNone(branch((-1, 0, 0, 0), (4, 0, 0, 0), 1, False))

    def test_refuses_corrupted_duplicated_missing_and_extra_rows(self):
        rows = self.rows
        good = "".join(rows)
        damaged = [
            good.replace("74 33", "73 33", 1),
            good.replace("set 5 25 25 1", "set 5 25 24 1", 1),
            good + rows[0],
            "".join(rows[:-1]),
            "".join(rows[:3] + rows[2:]),
            "x" * 500 + good,
        ]
        for i, raw in enumerate(damaged):
            self.assertNotEqual(raw, good)
            with self.subTest(case=i), self.assertRaises(ValueError):
                check(io.StringIO(raw))
