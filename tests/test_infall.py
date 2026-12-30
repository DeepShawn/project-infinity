import unittest
from math import isclose

from benchmarks.infall import audit, crossing, step, verify
from tools.stream_check import choice, sequence, valid


class FlowTests(unittest.TestCase):
    def test_real_roots_use_opposite_signs(self):
        zero = (0., 0., 0.)
        inside = (1., 0., 0., -1., 0., 0.)
        outside = (0., 0., 0., 1., 0., 0.)
        self.assertTrue(isclose(crossing(zero, inside, .08, 0), .92))
        self.assertEqual(step(crossing(zero, outside, .08, 1)), 80)
        self.assertEqual(step(crossing(zero, (.04, 0., 0., -.5, 0., 0.), .08, 1)), 240)
        self.assertEqual(step(crossing(zero, (.04, 0., 0., .5, 0., 0.), .08, 1)), 80)
        for g, mode in [(inside, 1), (outside, 0), ((.08, 0., 0., 1., 0., 0.), 1)]:
            with self.assertRaises(ValueError):
                crossing(zero, g, .08, mode)

    def test_detects_a_single_shift_or_repeated_trace(self):
        group = [(0., 0., 0., 80./i, 0., 0.) for i in range(100, 220, 10)]
        ticks = list(range(100, 220, 10))
        edges = [150, 159, 5, 6, 6, 7]
        def run(g, t, e):
            return verify((0., 0., 0.), .08, g, t, e, 1)
        self.assertEqual(run(group, ticks, edges), (150, 159))
        for i in range(12):
            shifted = ticks[:]
            shifted[i] += 1
            with self.assertRaises(ValueError):
                run(group, shifted, edges)
        with self.assertRaises(ValueError):
            run(group[:11]+group[:1], ticks, edges)
        with self.assertRaises(ValueError):
            run(group, ticks, [150, 160, 5, 6, 6, 7])
        with self.assertRaises(ValueError):
            audit(["W 7 32 24000 23996 21 11998"])

    def test_a_real_witness_is_required_on_both_routes(self):
        self.assertEqual(choice({"counts": [6, 7]}), "flow-next")
        self.assertEqual(choice({"counts": [12, 12]}), "flow-next")
        for result, counts in ((1, [6, 6]), (2, [4, 7]), (2, [7, 3])):
            start = dict(knot=12, tick=0, area=.1, counts=[0, 0], result=0,
                         note="", held=0, axis=[1., 0., 0.], zoom=1., surface="1")
            s = dict(start, counts=counts, tick=500)
            win = dict(s, result=result, held=500)
            v = {"empty": start, "hint": dict(start, note="first"), "stream-1": s,
                 "record": win, "later": dict(win, tick=860, counts=[10, 12]), "again": win}
            valid(v)
            self.assertEqual(len(list(sequence(v))), 6)
            for damage in (dict(again=s), dict(record=dict(win, result=3-result)),
                           dict(later=dict(win, tick=513)), dict(hidden=s)):
                with self.assertRaises(ValueError):
                    valid(v | damage)
