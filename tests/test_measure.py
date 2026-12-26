import unittest
from benchmarks.measure import read_run, results


class SampleReader(unittest.TestCase):
    def test_units_and_every_sample_are_preserved(self):
        stats = results([read_run(f"item {x} 个/秒 名称 含空格") for x in [9, 3, 5]])["item"]
        self.assertEqual(stats["median"], 5)
        self.assertEqual(stats["samples"], [9, 3, 5])
        self.assertEqual(stats["unit"], "个/秒")
        self.assertEqual(stats["name"], "名称 含空格")

    def test_partial_or_invalid_measurements_are_not_successes(self):
        for line in ["", "item 0 Hz task", "item nan Hz task", "item inf Hz task", "a 1 Hz task\na 2 Hz task"]:
            with self.assertRaises(ValueError):
                read_run(line)
        with self.assertRaises(ValueError):
            results([read_run("a 1 Hz task"), read_run("b 2 Hz task")])
        with self.assertRaises(ValueError):
            results([read_run("a 1 秒 task"), read_run("a 1 Hz task")])
