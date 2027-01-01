import base64
import unittest
import zlib

from benchmarks.correspondence import Correspondence, PAGE, TURNS, read
from benchmarks.windpost import permutation


def card(first):
    raw = b'\x01INK2\x93\x04\x01\0\0' + bytes([first]) + bytes(527)
    wire = b'\x9a\x04' * 2 + raw
    body = '∞W'.encode()+b'\x01'+zlib.crc32(wire).to_bytes(4, 'little')+wire
    return base64.urlsafe_b64encode(body).rstrip(b'=')


class Pigments(unittest.TestCase):
    def test_missing_gold_supplementary_data_and_wrong_street(self):
        c = card(3)
        self.assertEqual(read(c, 0, 0)[1], 1)
        for arg in (card(2), card(0), c + b'=', c[:-1], c+b'a'*800):
            with self.assertRaises(ValueError):
                read(arg, 0, 0)
        with self.assertRaises(ValueError):
            read(c, 0, 1)

    def test_same_positions_same_directions_wrong_artist(self):
        m = Correspondence(card(3), 0, 0)
        ink = bytes([33 + 63])+b'!'*(PAGE*2-1)
        dye = bytes([33 + 42])+b'!'*(PAGE*2-1)
        self.assertEqual(m.measure(ink, dye), 6)
        with self.assertRaisesRegex(ValueError, "dye"):
            m.measure(ink, bytes([33 + 21])+dye[1:])
        m.letters = {k: not v for k, v in m.letters.items()}
        self.assertEqual(m.measure(ink, bytes([33 + 21])+dye[1:]), 0)

    def test_no_rotation_at_saturation(self):
        self.assertFalse(TURNS[63])
        self.assertTrue(TURNS[21] and TURNS[42])
        m = Correspondence(card(3), 0, 0)
        self.assertEqual(m.collide(False), m.letters)
        wires = permutation(set(), 4)
        for _ in range(80):
            m.forward(wires, True)
        for _ in range(80):
            m.backward(wires)
        self.assertEqual(m.letters, m.original)
