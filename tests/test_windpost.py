import unittest

from benchmarks.windpost import D, N, W, PAGE, SITES, Model, collide, permutation, raster
from tools.wind_check import measured


class WindTests(unittest.TestCase):
    def test_all_velocities_and_holes_are_reversible(self):
        for mask in range(64):
            before = [k for k in range(6) if (mask >> k) & 1]
            for turn in (-1, 1):
                after = collide(mask, turn)
                self.assertEqual(len(before), len(after))
                for axis in (0, 1):
                    self.assertEqual(sum(D[d][axis] for d in before), sum(D[d][axis] for d in after))
                back = collide(sum(1 << d for d in after), -turn)
                self.assertEqual(sorted(back), before)

    def test_top_row_rock_reflects_instead_of_duplicating_at_the_seam(self):
        for gate in range(N):
            rock = PAGE + gate*(W//N)
            f, back, sample = permutation({rock}, gate)
            self.assertEqual(len(f), (SITES-1)*6)
            southeast = 6*(PAGE-1)+1
            self.assertEqual(f[southeast], southeast+3)
            self.assertNotIn(southeast, sample)
            self.assertEqual(back[f[southeast]], southeast)
            self.assertEqual(len(sample), 2*W-2)
        with self.assertRaises(ValueError):
            permutation({0}, 0)

    def test_reversed_path_has_a_real_clock(self):
        wires = permutation(set(), 7)
        initial = [0]*PAGE
        initial[-6:] = [42, 9, 48, 7, 14, 21]
        m = Model(initial)
        copy = m.state.copy()
        for _ in range(23):
            m.forward(wires, True)
        self.assertNotEqual(m.state, copy)
        self.assertEqual(23, m.tick)
        for _ in range(23):
            m.backward(wires)
        self.assertEqual(0, m.tick)
        self.assertEqual(m.state, copy)

    def test_city_measurements_and_orientation(self):
        a, b = measured()
        self.assertEqual([a["lost"], b["lost"]], [951, 946])
        for town in (a, b):
            gate, v = town["gate"], town["south"]
            self.assertEqual(town["north"], v[gate:]+v[:gate])
            self.assertEqual(sum(v), town["crossings"])
        with self.assertRaises(ValueError):
            raster([(0, 0, 1, 0, 0, -1, 1, 1)])
