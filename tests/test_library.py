"""Independent checks of the light-time oracle, including rejection cases."""
from decimal import Decimal as D
import unittest

from benchmarks.library import analytic, check_speed, distance, inspect


class RoundTripTests(unittest.TestCase):
    def test_motion_changes_the_return_and_not_the_reflection(self):
        outbound, rest = analytic(0)
        self.assertEqual(rest, 2 * outbound)
        self.assertEqual(analytic(20)[0], outbound)
        self.assertLess(analytic(1)[1], rest)
        self.assertGreater(analytic(-1)[1], rest)
        for i in range(-49, 50):
            t = analytic(i)[1]
            b = D(i) * t / 250
            self.assertLess(abs(t-outbound-distance([4*b, 3*b, 0], [D(4), D(-2), D(5)])),D('1e-22'))

    def test_lightspeed_receiver_is_outside_the_contract(self):
        for k in [-50, 50, 83]:
            with self.assertRaises(AssertionError):
                analytic(k)

    def test_tampered_flight_time_is_rejected(self):
        mirror, receipt = analytic(-49)
        check_speed(-49, mirror, receipt)
        with self.assertRaises(AssertionError):
            check_speed(-49, mirror, receipt+D('0.001'))

    def test_the_same_lesson_cannot_be_counted_twice(self):
        # A single packet cannot replace an entire set of city histories.
        with self.assertRaises(AssertionError):
            inspect(["S 0 奇恒 1144 1149 1 2 3", "S 0 奇恒 1144 1149 1 2 3"])
