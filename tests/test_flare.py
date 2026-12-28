"""Recompute the held-out draw comparisons without a GPU."""
import json
import unittest
from pathlib import Path

from benchmarks.flare import readback, summarize


class FlareTests(unittest.TestCase):
    root = Path(__file__).resolve().parents[1] / "docs/benchmark/flare-0.26.1"

    def test_repeat_published_medians(self):
        verified = summarize(self.root)
        self.assertEqual(verified, json.loads((self.root / "medians.json").read_bytes()))
        self.assertEqual(len(verified["Gl"]["frames"]), 10)

    def test_reject_unpaired_or_invalid_observations(self):
        text = (self.root / "gl.txt").read_text()
        for old, replacement in [
            ("Gl ", "Vulkan "), ("first true", "first false"),
            ("Clash frame 2", "Clash frame 1"), ("c0ac29e247838c3b", "0000000000000000"),
            ("specks 602", "specks 302"), ("changed 0", "changed 1"),
            ("pixels 0", "pixels 1"), ("readback edges", "readback middle"),
            ("[skip, force] [", "[skip, force] [1, "),
            ("[skip, force] [", "[skip, force] [-"),
            ("[skip, force] [", "[skip, force] [true, "),
        ]:
            bad = text.replace(old, replacement, 1)
            self.assertNotEqual(bad, text)
            with self.subTest(old=old), self.assertRaises(ValueError):
                readback(bad, "Gl")
        for bad in (text.rstrip().rsplit("\n", 1)[0], text + text):
            with self.assertRaises(ValueError):
                readback(bad, "Gl")
