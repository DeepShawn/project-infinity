"""Cross-check and then damage actual observations from the Linux window."""
import copy
import unittest

from benchmarks.inkshadow_replay import BASE, common, read, verify


class ReplayTests(unittest.TestCase):
    def setUp(self):
        self.run = read(BASE / "inkshadow-0.52.0/window.json")

    def test_real_window_takes_the_last_safe_branch(self):
        self.assertEqual(verify(self.run), "7684605a2a94d62fa6cf39221d693fd9c90d9ea164c4baf4a48e044f859359d6")
        self.assertEqual([0, 2, 1, 1, 2], [v["beat"] for v in self.run[:5]])
        self.assertFalse(self.run[1]["possible"])
        self.assertTrue(self.run[2]["possible"])
        self.assertEqual([0, 0, 0], self.run[2]["live"])
        self.assertEqual([0, 4], self.run[3]["live"])

    def test_even_untouched_exits_are_checked(self):
        for i, step in enumerate(self.run):
            for bit in range(32):
                with self.subTest(i=i, bit=bit), self.assertRaises(ValueError):
                    run = self.run[:]
                    run[i] = dict(step, open=step["open"] ^ (1 << bit))
                    verify(run)

    def test_reordering_timing_or_state_is_detected(self):
        for j, change in ((0, {"beat": False}), (2, {"live": [0, 0]}), (3, {"hint": 4}),
                          (4, {"possible": False}), (6, {"shadow": 9}), (12, {"solved": 1})):
            with self.subTest(j=j), self.assertRaises(ValueError):
                run = copy.deepcopy(self.run)
                run[j].update(change)
                verify(run)
        for run in (self.run[1:], list(reversed(self.run)), self.run + self.run[:1]):
            with self.assertRaises(ValueError):
                verify(run)

    def test_incomplete_browser_log_cannot_prove_offline_play(self):
        for complete, errors, transport in ((False, [], []), (True, ["failed"], []), (True, [], [])):
            with self.assertRaises(ValueError):
                common(dict(inkshadow={}, complete=complete, errors=errors, transport=transport))
