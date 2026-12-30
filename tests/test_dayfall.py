"""Independent limits and monotonicity of the eclipse audit."""
from math import acos, hypot, isclose, pi, sqrt
import unittest

from benchmarks.dayfall import AU, audit, covered, observe


class AngularInputs(unittest.TestCase):
    def test_unit_discs_and_exact_boundaries(self):
        self.assertEqual(covered(2., 1.), 0.)
        self.assertEqual(covered(39., 40.), 1.)
        self.assertEqual(covered(0., .5), .25)
        expected = (2*acos(.5)-sqrt(3)/2)/pi
        self.assertAlmostEqual(covered(1., 1.), expected, places=10)

    def test_very_large_moon_and_grazing(self):
        for r in [0.14, 1., 40., 100.]:
            start = abs(r-1.)
            y = [covered(start+(r+1-start)*i/40, r) for i in range(41)]
            self.assertTrue(all(a > b for a, b in zip(y, y[1:])))
            self.assertTrue(isclose(y[0], min(r**2, 1.)))
            self.assertLess(y[-1], 1e-12)

    def test_ground_motion_changes_the_parallax(self):
        z = AU*.000003
        def light(x):
            return observe((x, 0., z), (1., 0., 1.),
                           (.001, 0., .001003), .001, 1.e-6)
        a = light(0.)
        b = light(200000.)
        self.assertGreater(a[4], .99)
        self.assertLess(b[4], .6)
        self.assertGreater(hypot(*b[2:4]), hypot(*a[2:4]))

    def test_truncation_and_nonfinite_input(self):
        for rows in [[], ['S .01 .001 5000000'], ['S nan .001 5000000']]:
            with self.assertRaises(ValueError):
                audit(rows)
