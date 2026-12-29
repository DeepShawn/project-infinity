"""Independent roots, grazing contact and the shape of the experiment log."""
from io import StringIO
from math import hypot, isclose
from unittest import TestCase

from benchmarks.returning import HEADER, check, expected, roots


class ReturnChecks(TestCase):
    def test_even_root_and_both_endpoints_are_isolated_once(self):
        # (u - 1/2)^2 (u^2 - 1) has no sign change at the middle root.
        self.assertEqual(roots([-.25, 1, -.75, -1, 1]), [-1, .5, 1])
        self.assertEqual(roots([0, 1, 0, 0]), [0])
        with self.assertRaisesRegex(ValueError, "zero polynomial"):
            roots([0, 0])

    def test_a_tangent_continuation_is_not_a_second_impact(self):
        for k, sign in [(-6, "-"), (6, "+")]:
            direct, scattered = expected(k / 8, 10)
            self.assertEqual((direct[0], scattered[0]), ("D", sign))
            self.assertEqual(direct[3], 0)
            self.assertEqual(abs(direct[8]), 1.5)
        neg, pos = expected(0, 10.75)
        self.assertEqual(neg[0] + pos[0], "-+")
        self.assertAlmostEqual(neg[6], -pos[6], places=11)

    def test_the_measured_rim_can_precede_the_entrance(self):
        miss, first, second = expected(27 / 8, 17.5)
        self.assertEqual(miss[0] + first[0] + second[0], "M++")
        self.assertEqual((miss[3], miss[4], miss[5]), (0, 0, 30))
        self.assertTrue(first[2] < first[3] < first[5] < first[4])
        self.assertTrue(second[2] < second[3] < second[4] < second[5])
        for path in [first, second]:
            self.assertAlmostEqual(path[4] - path[2], 17.5, places=12)
            self.assertAlmostEqual(hypot(*path[-2:]), 15, places=11)
        direct, a, b = expected(19 / 8, 12)
        self.assertEqual(direct[0], "D")
        self.assertTrue(isclose(abs(a[5] - b[5]), .04010100068443, abs_tol=1e-11))

    def test_bad_ranks_nonfinite_fields_reversed_sign_and_missing_rows(self):
        header = ",".join(HEADER) + "\n"
        line = "-42,32,0,M,0,0,0,0,30,0,-15,0,1,0,15,0\n"
        for text, reason in [
            (header.replace("x,z", "z,x"), "column order"),
            (header, "wrong history at -42, 32"),
            (header + line, "wrong history at -42, 33"),
            (header + line * 2, "wrong history at -42, 33"),
            (header + line.replace(",0,M", ",1,M"), "wrong history"),
            (header + line.replace(",30,", ",nan,"), "stop"),
            (header + line.replace(",1,0,15,", ",-1,0,15,"), "vx"),
        ]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                check(StringIO(text))
