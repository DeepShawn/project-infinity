"""Check the independent clock solver on an exactly constructible array."""
from decimal import Decimal as D, localcontext
import itertools
import unittest

from benchmarks.fix import invert, diff, length


class TwoOrigins(unittest.TestCase):
    def test_two_emitters_with_axis_and_rational_distances(self):
        # On axis, the sources are 8 and 2 units away. The remaining
        # three stations see distances 34/3 and 16/3. Both gaps equal 6.
        with localcontext() as context:
            context.prec = 52
            a, b = D(16)/3, D(34)/3
            for offset in (0, 81):
                clocks = (
                    (D(3), D(0), D(0), D(8)+offset),
                    (D(5), a, D(0), b+offset),
                    (D(5), D(0), a, b+offset),
                    (D(5), -a, D(0), b+offset),
                )
                for order in itertools.permutations(clocks):
                    first, second = invert(order)
                    self.assertLess(length(diff(first, (-5, 0, 0, offset))), D("1e-40"))
                    self.assertLess(length(diff(second, (5, 0, 0, 6+offset))), D("1e-40"))

    def test_a_flat_array_cannot_determine_the_height(self):
        with self.assertRaises(AssertionError):
            list(invert([tuple(map(D, row)) for row in (
                (0, 0, 0, 0), (2, 0, 0, 1), (3, 3, 0, 2), (0, 1, 0, 1),
            )]))

    def test_a_squared_future_root_cannot_pass_as_an_emission(self):
        # The four corners lie 3 units from (0,0,0), so t=7 can be an
        # emission. The second algebraic root, t=13, is in their future.
        clocks = [tuple(map(D, row)) for row in (
            (3, 0, 0, 10), (-3, 0, 0, 10), (0, 3, 0, 10), (0, 0, 3, 10),
        )]
        with localcontext() as context:
            context.prec = 52
            events = invert(clocks)
            self.assertEqual(next(events), (0, 0, 0, 7))
            with self.assertRaises(AssertionError):
                next(events)
