"""Refuse a malformed offline table before replacing the shipped outlines."""
from pathlib import Path
import struct
from unittest import TestCase

from tools.pixel import ASCII, check


class GlyphCoverage(TestCase):
    @classmethod
    def setUpClass(cls):
        src = Path(__file__).resolve().parents[1] / "assets/fonts/pixel.bin"
        cls.data = src.read_bytes()
        cls.count, = struct.unpack_from("<H", cls.data, ASCII)
        cls.codes = struct.unpack_from(f"<{cls.count}H", cls.data, ASCII + 2)
        cls.start = ASCII + 2 + 2 * cls.count

    def test_small_screen_carries_the_knock_title_before_download(self):
        need = set(map(ord, "叩门"))
        self.assertEqual(check(self.data, need), self.count)
        damaged = bytearray(self.data)
        at = self.start + 32 * self.codes.index(ord("叩"))
        damaged[at:at+32] = bytes(32)
        with self.assertRaisesRegex(ValueError, "叩 U\\+53E9"):
            check(damaged, need)

    def test_a_missing_entry_names_the_character(self):
        code = ord("叩")
        codes = list(self.codes)
        i = codes.index(code)
        codes.pop(i)
        at = self.start + 32 * i
        damaged = (self.data[:ASCII] + struct.pack(f"<{self.count}H", len(codes), *codes)
                   + self.data[self.start:at] + self.data[at+32:])
        with self.assertRaisesRegex(ValueError, "叩 U\\+53E9"):
            check(damaged, [code])

    def test_rejects_bad_length_and_broken_search_order(self):
        bad = bytearray(self.data)
        bad[ASCII+2:ASCII+4] = bad[ASCII+4:ASCII+6]
        for data in (self.data[:ASCII], self.data[:-1], self.data + b"x", bad):
            with self.assertRaises(ValueError):
                check(data, [])
