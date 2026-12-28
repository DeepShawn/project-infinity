import json
from pathlib import Path
import unittest

from benchmarks.vault import compare, read


class Vault(unittest.TestCase):
    root = Path(__file__).resolve().parents[1] / "docs/benchmark/vault-0.26.2"

    def setUp(self):
        self.prior = (self.root / "was.csv").read_text()
        self.current = (self.root / "now.csv").read_text()

    def test_repeat_reports(self):
        self.assertEqual(compare(self.prior, self.current), json.loads((self.root / "bytes.json").read_bytes()))
        with self.assertRaises(ValueError):
            compare(self.current, self.prior)

    def test_incomplete_release_or_measurement(self):
        rows = self.current.splitlines()
        with self.assertRaises(ValueError):
            read("\n".join(rows[:-1]), True)
        for col in range(11):
            bad = rows.copy()
            parts = bad[4].split(",")
            parts[col] = "1" if col >= 5 else "0"
            bad[4] = ",".join(parts)
            with self.subTest(column=col), self.assertRaises(ValueError):
                read("\n".join(bad), True)

    def test_card_or_size_change(self):
        with self.assertRaises(ValueError):
            compare(self.prior, self.current.replace("llvmpipe", "another adapter"))
        with self.assertRaises(ValueError):
            compare(self.prior, self.current.replace(",9437184,", ",19437184,", 1))
