"""Small exact cases for the checker itself. Actual trajectories come from Rust."""
from unittest import TestCase

from benchmarks.foldway import run


class FoldwayTests(TestCase):
    header = "S 0 0 西 东 8 9 400 18 100".split()
    trial = """G 0 1 4 8
G 1 0 5 10
G 1 3 7 7
G 0 2 7 7
T 0 0 1 0 12 0 0 0
T 1 0 1 0 12 1 0 0
T 2 0 1 1 23.4375 1 0 0
T 3 0 1 1 23.4375 1 0 0
T 4 1 1.25 1 23.4375 1 0 0
T 5 1 1.25 1 23.4375 0 0 0
T 6 1 1.25 1 23.4375 0 1 0
T 7 1 1.25 1 23.4375 0 1 1"""

    def compare(self, sample):
        return run(self.header, [row.split() for row in sample.splitlines()])

    def test_cargo_can_cross_before_the_carrier(self):
        measured = self.compare(self.trial)
        self.assertEqual((measured["kg"], measured["scale"], measured["split_ticks"]),
                         ("375/16", "5/4", 2))

    def test_seal_mass_cannot_use_its_carriers_cubed_height(self):
        with self.assertRaisesRegex(ValueError, "cargo mass"):
            self.compare(self.trial.replace("23.4375", "12", 1))

    def test_anisotropic_door_is_not_a_similarity(self):
        with self.assertRaisesRegex(ValueError, "non-uniform gate"):
            self.compare(self.trial.replace("5 10", "5 9"))

    def test_receipt_requires_a_drop(self):
        with self.assertRaisesRegex(ValueError, "premature latch"):
            self.compare(self.trial.replace("23.4375 1 0 0", "23.4375 1 1 0", 1))
