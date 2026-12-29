"""The independent comparator must resolve a narrow angle, with both rays in front."""
import math
import unittest

from benchmarks.parallax import ARC, UNITS, altitude, angle, fit, sub, unit


class Parallax(unittest.TestCase):
    def test_parsec_and_no_motion(self):
        a, b, p = (-1., 0., 0.), (1., 0., 0.), (0., 0., ARC)
        u, v = unit(sub(p, a)), unit(sub(p, b))
        self.assertAlmostEqual(angle(u, v), 2., places=9)
        self.assertEqual(angle(u, u), 0.)
        self.assertAlmostEqual(fit(a, b, u, v), ARC / UNITS, places=10)

    def test_intersection_uses_both_sightlines(self):
        a, b = (3., -1., .2), (-5., 2.5, .4)
        target = (1.2 * UNITS, 4.7 * UNITS, -3.1 * UNITS)
        u, v = unit(sub(target, a)), unit(sub(target, b))
        for x, y, p, q in ((a, b, u, v), (b, a, v, u)):
            self.assertAlmostEqual(fit(x, y, p, q), math.hypot(*target) / UNITS, places=9)
        with self.assertRaises(AssertionError):
            fit(a, b, u, tuple(-q for q in v))
        with self.assertRaises(AssertionError):
            fit(a, b, u, (v[0], v[1], v[2] + 1e-4))

    def test_same_star_below_horizon_across_equator(self):
        p = (0., 2. * UNITS, 0.)
        south = (math.sqrt(.75), -.5, 0.)
        north = (math.sqrt(.75), .5, 0.)
        for up, alt in ((south, -30.), (north, 30.)):
            self.assertAlmostEqual(altitude((0., 0., 0.), up, p), alt, places=10)
