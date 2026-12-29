"""Reject a sign flip even when every three-dimensional axis still agrees."""
from math import dist
from unittest import TestCase

from benchmarks.spin import I, compose, geometry, lift, transform, verify


def carry(route):
    axes = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
    sign = I
    points, roads = geometry()
    last = 0
    for to in route:
        if to not in roads[last]:
            raise ValueError("broken path")
        axes = compose(transform(points[last], points[to]), axes)
        sign = lift(axes, sign)
        last = to
    return axes, sign


class LiftTests(TestCase):
    def test_an_eclipse_preserves_the_frame_twice(self):
        eclipse = (1, 15, 6, 7, 21, 0)
        before, _ = carry(())
        after, signed = carry(eclipse)
        later, twice = carry(eclipse * 2)
        for a,b,c in zip(before, after, later):
            self.assertLess(dist(a, b), 1e-12)
            self.assertLess(dist(a, c), 1e-12)
        self.assertAlmostEqual(signed[0], -1.)
        self.assertAlmostEqual(twice[0], 1.)
        with self.assertRaisesRegex(ValueError, "continuous"):
            lift(after, I)

    def test_twins_share_all_three_axes(self):
        a, positive = carry((1,2,4,16,21,0))
        b, negative = carry((1,15,6,8,10,0))
        for x,y in zip(a,b):
            self.assertLess(dist(x,y),1e-12)
        self.assertAlmostEqual(dist(positive,negative),2.)
        self.assertLess(dist(positive,(1/3,-2/3,0.,-2/3)),1e-12)

    def test_even_a_hidden_sign_error_is_fatal(self):
        row = "L 7976472 54 0 0 0 0 0 0 1 0 0.5833333333333334 0.41666666666666663"
        for damaged, why in [
                (row, "expected L at 2"),
                (row.replace(" 54 ", " -54 "), "wrong sign"),
                (row.replace(" 1 0 ", " 0 1 "), "output power"),
                (row.replace("0.41666666666666663","nan"), "output power")]:
            with self.subTest(why=why), self.assertRaisesRegex(ValueError,why):
                verify([damaged])
