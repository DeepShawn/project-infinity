import unittest
from math import dist

from benchmarks.flutter import (check, derivative, first, initial, orbit)


class FlutterTests(unittest.TestCase):
    def test_radial_and_equal_opposite_at_fixed_positions(self):
        original = initial(0)
        for strength in (-1000, -295, 1, 263, 264, 1000):
            with self.subTest(strength=strength):
                after = initial(strength)
                self.assertEqual(original[:6], after[:6])
                self.assertEqual(original[10:], after[10:])
                self.assertEqual(derivative(original)[6:], derivative(after)[6:])
                dx, dz, du, dv = [a-b for a, b in zip(after[6:10], original[6:10])]
                self.assertAlmostEqual(dx + du, 0., places=14)
                self.assertAlmostEqual(dz + dv, 0., places=14)
                self.assertAlmostEqual(dx * after[1] - dz * after[0], 0., places=14)
                self.assertGreater((dx * after[0] + dz * after[1]) * strength, 0.)

    def test_inclusive_crossing_and_refinement(self):
        self.assertEqual(first([0, 0.999, 1, 1.001]), 2)
        self.assertIsNone(first([0, 0.999]))
        a, b = orbit(264, 8), orbit(264, 16)
        self.assertEqual(len(a), 361)
        self.assertLess(max(dist(x, y) for x, y in zip(a, b)), 1e-6)

    def test_corrupt_measurements_are_rejected(self):
        row = "0 0 0 0 0 0 0 0"
        for rows in ([row], [row, row], ["0 1 0 0 0 0 0 0"], ["0 0 nan 0 0 0 0 0"],
                     ["0 0 1 0 0 0 0 0"], ["0 0 0 0 0 1 0 0"]):
            with self.subTest(rows=rows), self.assertRaises(AssertionError):
                check(rows)
