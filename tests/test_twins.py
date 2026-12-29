from io import StringIO
import unittest

from benchmarks.twins import basis, choices, mask, truth, verify


class TwinPorts(unittest.TestCase):
    def test_same_base_different_north(self):
        _, first = truth([0, 1, 11, 0])
        _, match = truth([0, 1, 11, 0, 14, 21, 0])
        _, flipped = truth([0, 1, 11, 0, 21, 14, 0])
        self.assertAlmostEqual(first, 31.5863381, places=5)
        self.assertLess(match, 1e-9)
        self.assertAlmostEqual(flipped, 2 * first, places=6)
        left, blocked = choices([0, 1, 11, 0])
        self.assertEqual(blocked, {1, 11})
        self.assertNotIn(11, left)

    def test_local_north_is_a_tangent_at_all_24_homes(self):
        for h in range(24):
            arrow, local = basis(h)
            p, _ = truth((h,))
            self.assertEqual(local(arrow), p)
            self.assertAlmostEqual(sum(v**2 for v in arrow), 1)
            self.assertEqual(p[0], -p[1])
            self.assertEqual(p[2:], (0., 0.))

    def test_bad_arrow_or_false_victory_is_detected_before_next_step(self):
        row = f'0 {mask(choices((0,))[0])} 0 24 0 1 -1 1 0 0 0 0 0 0\n'
        for record,why in [(row, 'missing prefix'),(row.replace('-1 1', '1 1'), 'arrow'),
                           (row.replace('24 0', '24 1'), 'goal'),
                           (row.replace('0 24', '1 24'), 'ports'),(row.rstrip()[:-1]+'nan', 'angle')]:
            with self.assertRaisesRegex(ValueError, why):
                verify(StringIO(record))
