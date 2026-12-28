"""Regression tests for the independent astrometric plate reader."""
from unittest import TestCase

from benchmarks.dark_star import digitize, expected, model, tables, verify


def expose(stage, x, z, mass, side, optic):
    return digitize(model(stage, x, z, mass, side, optic, subdivisions=2))


class DarkStarTests(TestCase):
    def test_rounding_on_both_sides_of_the_origin(self):
        self.assertEqual(digitize([-1.5, -0.5, 0, 0.5, 1.5]), (-2, -1, 0, 1, 2))

    def test_all_exposure_keys_and_spectral_columns_are_required(self):
        keys = list(expected())
        self.assertEqual(len(keys), 7371)
        self.assertEqual(len(set(keys)), len(keys))

        def encode(k):
            return " ".join(map(str, k)) + " 0" * (54 if k[-1] == 1 else 36)

        lines = list(map(encode, keys))
        self.assertEqual(sum(map(len, tables(lines).values())), 279936)
        for bad in [lines[:-1], [lines[0], lines[0]], [lines[0]+" 0"],
                    [encode((1, 3, -2, 3, -1, 1))[:-2]], [""]]:
            with self.assertRaises(ValueError):
                tables(bad)

    def test_an_error_of_one_pixel_cannot_pass_the_refined_check(self):
        key = (2, -2, 4, 2, -1, 7)
        film = expose(*key)
        self.assertEqual(film[-1], 990)
        verify({key: film})
        with self.assertRaisesRegex(ValueError, "measurement"):
            verify({key: film[:-1] + (989,)})

    def test_spectrum_changes_sign_but_not_the_picture(self):
        a, b = [expose(1, 3, -2, 3, sign, 1) for sign in (-1, 1)]
        for start in range(0, 54, 3):
            self.assertEqual(a[start:start+2], b[start:start+2])
            self.assertEqual(a[start+2], -b[start+2])
        self.assertEqual((a[-4], b[-4]), (34, -34))

    def test_mirror_and_no_intervention_are_different_experiments(self):
        def sky(sign, optic):
            return expose(2, -2, 4, 2, sign, optic)

        gaps = []
        for sensor in [0, 2, 3, 4, 5, 6, 7]:
            a, b = sky(-1, sensor), sky(1, sensor)
            self.assertEqual(a[:6], b[:6])  # Day 10 precedes the launch.
            gaps.append(max(abs(i-j) for i, j in zip(a, b, strict=True)))
        self.assertEqual(gaps, [0, 0, 0, 0, 1, 1, 43])
        self.assertEqual((sky(-1, 7)[-1], sky(1, 7)[-1], sky(-1, 0)[-1]), (990, 947, 971))
