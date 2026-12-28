"""The two ways of measuring a worst-case pixel bin must agree."""
from itertools import combinations, product
from unittest import TestCase

from benchmarks.dither import worst
from tools.meridian_check import candidate, largest_gap


class DetectorTests(TestCase):
    def test_boundary_gaps_agree_with_half_open_pixel_intersections(self):
        for n in range(1, 5):
            for axis in product(range(4), repeat=n):
                self.assertEqual(largest_gap(iter(axis)), worst(axis), axis)

    def test_every_sharp_arrangement_visits_each_row_and_column(self):
        sharp = []
        for plan in combinations(range(16), 4):
            xs, ys = [i % 4 for i in plan], [i // 4 for i in plan]
            width, height = largest_gap(xs), largest_gap(ys)
            # One lattice unit equals 1/8 of a pixel. The radius is half
            # the diagonal. Test against 9/50 without a floating point sqrt.
            ok = (width**2 + height**2) * 2500 < 81 * 256
            self.assertEqual(ok, len(set(xs)) == len(set(ys)) == 4, plan)
            if ok:
                sharp.append(plan)
        self.assertEqual(len(sharp), 24)

    def test_the_lens_cannot_choose_if_a_candidate_is_missing_or_ambiguous(self):
        film = dict(choices=[6, 12, 54, 60, 66, 72, 78], lights=[[1, 0, 0] for _ in range(7)])
        with self.assertRaises(ValueError):
            candidate(film)
        film["lights"][2] = [1, 1, 1]
        self.assertEqual(candidate(film), 2)
        film["lights"][3] = [1, 1, 1]
        with self.assertRaises(ValueError):
            candidate(film)
        film["lights"].pop(3)
        with self.assertRaises(ValueError):
            candidate(film)
