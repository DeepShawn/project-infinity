"""Negative controls for the independent spherical transport reader."""
from unittest import TestCase

from benchmarks.armillary import Reader, apply, experiment, geometry, rotation, verify


# Complete the first branch of the triangle (01 -> 02 -> 01 -> any).
# The third hop never returns home. Even this prefix needs a guide row.
BRANCH = """T 0 3
G 0 0 2097154 2
G 1 1 2048 1
G 2 24 0 0
R 577 -36 9 -9 0 0
R 578 -36 9 0 9 0
R 586 -9 36 0 9 0
R 587 -9 36 9 0 0
R 588 -36 9 0 -9 0
R 590 -36 9 9 0 0
R 597 -9 36 -9 0 0
R 599 -9 36 0 -9 0
"""


class TransportTests(TestCase):
    def test_faces_and_reverse_rotation(self):
        points, roads = geometry()
        for p, choices in enumerate(roads):
            for q in choices:
                self.assertIn(p, roads[q])
                self.assertEqual(len(set(choices).intersection(roads[q])), 3)
                a = rotation(points[p], points[q])
                b = rotation(points[q], points[p])
                arrow = (-1, 1, 0, 0)
                for start, end in zip(arrow, apply(b, apply(a, arrow))):
                    self.assertAlmostEqual(start, end, places=13)

    def test_one_wrong_row_breaks_the_branch(self):
        points, roads = geometry()
        turns = {(i, j): rotation(points[i], points[j])
                 for i, row in enumerate(roads) for j in row}
        cases = [
            (BRANCH, "expected G at 13"),
            (BRANCH.replace("G 2 24 0 0\n", ""), "expected G at 4"),
            (BRANCH.replace("24 0 0", "24 2 1"), "wrong guidance"),
            (BRANCH.replace("577", "578"), "missing walk"),
            (BRANCH.replace("-36", "-35"), "wrong transported arrow"),
            (BRANCH.replace("-9 0 0", "-9 0 1"), "wrong verdict"),
        ]
        for text, error in cases:
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                experiment(Reader(text.splitlines()), 0, roads, turns)

    def test_no_missing_or_nonfinite_targets(self):
        points, roads = geometry()
        line = "P 0 " + str(sum(1 << j for j in roads[0])) + " "
        line += " ".join(map(str, points[0]))
        with self.assertRaisesRegex(ValueError, "wrong finger target"):
            verify([line + " NaN 0"])
        with self.assertRaisesRegex(ValueError, "expected P at 2"):
            verify([line + " 1 0"])
        with self.assertRaisesRegex(ValueError, "invalid row"):
            verify([line + "1" * 256])
