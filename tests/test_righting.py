"""Catch false closures, impossible hints and disguised driven rotation."""
import math
import unittest

from benchmarks.righting import QUESTS, graph, physical, shift, check


class Righting(unittest.TestCase):
    def test_algebraic_area_does_not_count_retracing(self):
        def area(line):
            p = c = 0
            for q in line:
                p, c = shift(p, q, c)
            self.assertEqual(p, 0)
            return c/2
        square = [1, 6, 5, 0]
        self.assertEqual(area(square), 1)
        self.assertEqual(area(square*2), 2)
        self.assertEqual(area(square + [5, 6, 1, 0]), 0)

    def test_measured_velocities_exchange_momentum(self):
        t, x, y, ship, masses, energy = physical(1, 6, 16)
        self.assertAlmostEqual(x*x + y*y, 7/13)
        self.assertAlmostEqual(math.degrees(t), 5.25)
        self.assertGreater(energy, 0)
        self.assertGreater(ship, .1)
        self.assertAlmostEqual(ship, -masses, places=9)

    def test_shortest_solutions_and_impossible_suffixes(self):
        for i, (_, budget, _) in enumerate(QUESTS):
            g, count = graph(i)
            self.assertEqual(count, [1, 2, 1, 1, 1][i])
            self.assertEqual(g[i, 0, 0, 0][2], budget)
            self.assertEqual(g[i, budget, 0, 0][2:], (-1, {-1}, 0))

    def test_no_patched_answer_or_fabricated_momentum(self):
        cases = [
            ("Q 0 -4.5 4 0", "altered quest"),
            ("P 0 1 0 0 0.5 0 0.000000001 0 0", "motion mismatch"),
            ("P 0 1 0 0 0.5 0 0 0 nan", "physical mismatch"),
            ("V 0 0 0 0 0 0 4 5 34", "incorrect route"),
            ("V 0 0 0 0 0 1 0 -1 34", "incorrect route"),
            ("V 0 0 0 0 0 0 4 1 34", "incomplete output"),
        ]
        for line, reason in cases:
            with self.subTest(line=line), self.assertRaisesRegex(ValueError, reason):
                check([line])
