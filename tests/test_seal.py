import json
import unittest
from benchmarks.seal import (START, STOPS, BEADS, GOALS, arc, blocked,
                             proper, turn, verify, walk)


class StampTests(unittest.TestCase):
    def test_integer_test_is_not_limited_to_endpoints(self):
        self.assertAlmostEqual(90*arc(BEADS[0], STOPS[1][0], 4), 35.876249237, places=7)
        self.assertIsNone(arc(BEADS[0], STOPS[1][1], 4))
        self.assertEqual(blocked(1, START, 4)[1:], (0, 0))
        self.assertEqual(blocked(1, START, 5)[1:], (0, 1))
        self.assertIsNone(blocked(0, START, 5))
        with self.assertRaisesRegex(ValueError, "overlapping"):
            arc(BEADS[0], BEADS[0], 4)

    def test_graph_from_scratch(self):
        for i in range(3):
            graph = {(f, a): turn(f, a) for f in proper() for a in range(6)
                     if blocked(i, f, a) is None}
            self.assertEqual(1152 - len(graph), [0, 84, 80][i])
            self.assertNotIn(GOALS[i], walk(graph, START, 4))
            self.assertEqual(walk(graph, START, 6)[GOALS[i]], [2, 4, 9][i])

    def test_incomplete_or_incorrect_contact_exports_are_rejected(self):
        hit = blocked(1, START, 4)[0]
        event = ["edge", 1, START, 4, turn(START, 4), [0, 0, hit], 4, 255]
        with self.assertRaisesRegex(ValueError, "incomplete graph"):
            verify([json.dumps(event)])
        with self.assertRaisesRegex(ValueError, "duplicate edge"):
            verify([json.dumps(event)]*2)
        for fake, reason in [(None, "wrong contact"), ([1, 0, hit], "wrong contact"),
                             ([0, 0, hit + 0.01], "time of impact")]:
            event[5] = fake
            with self.assertRaisesRegex(ValueError, reason):
                verify([json.dumps(event)])


if __name__ == "__main__":
    unittest.main()
