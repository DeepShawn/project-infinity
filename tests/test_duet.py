"""A real question and its reply from the handbook, plus well-formed
containers with altered footsteps. The same pair can be opened offline."""
import base64
import json
import unittest
import zlib

from benchmarks.duet import MAX, SIZE, bitset, check, decode, envelope, report, validate
from benchmarks.inkshadow import reverse_layers, street
from tools.guide import BOOK
from tools.postmark_check import unpack


def literal(raw):
    def length(n):
        return bytes([128 | n % 128, n >> 7])
    full = b"\x01DUET" + length(len(raw)) + raw
    body = length(len(full)) * 2 + full
    return "∞W".encode() + b"\x01" + zlib.crc32(body).to_bytes(4, "little") + body


class DuetTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        chapter = BOOK.read_text("utf-8").split("\nA\tduet\t", 1)[1].split("\nA\t", 1)[0]
        cls.q, cls.r = [s.split("\t")[1] for s in chapter.splitlines() if s.startswith("W\t")]
        cls.ask, cls.reply = decode(cls.q), decode(cls.r)
        cls.original = unpack(cls.reply, header="∞W".encode()+b"\x01")[b"DUET"]
        cls.ink, cls.red, cls.white = envelope(cls.reply)
        cls.raw = b"\x01\x00\x00" + cls.ink
        cls.contacts = [[4, 9], [10, 31]]
        cls.roads = street(cls.raw)[0]
        layers = reverse_layers(cls.roads, cls.contacts)
        cls.masks = []
        for t, a in enumerate(cls.white[:-1]):
            allowed = cls.roads[a] | {a}
            cls.masks.append([bitset(allowed), bitset(allowed & layers[t+1])])

    def test_two_real_letters_and_two_solutions(self):
        self.assertEqual(self.red, [0, 4, 8, 9, 25, 26, 27, 23, 7, 11, 15])
        self.assertEqual(self.white, [0, 4, 8, 9, 9, 25, 26, 27, 31, 31, 31])
        puzzle, reply = validate(self.ask), validate(self.reply)
        self.assertEqual(puzzle, dict(reply, white=[0]))
        self.assertEqual(self.contacts, puzzle["contacts"])
        self.assertEqual(self.reply, decode(base64.urlsafe_b64encode(self.reply).decode().rstrip("=")))
        checked, choices, forks = check(self.raw, 0, self.ask, self.reply, self.masks)
        self.assertEqual(reply, checked)
        self.assertGreater(choices, len(self.masks))
        self.assertGreater(forks, 0)
        later = [0, 4, 8, 9, 9, 9, 9, 25, 26, 27, 31]
        letter = literal(self.original[:-10] + bytes(later[1:]))
        self.assertEqual(validate(letter), dict(reply, white=later))
        self.assertEqual(sum(x != y for x, y in zip(later, self.white)), 5)

    def test_reject_legal_moves_that_miss_the_gold_deadline(self):
        late = [0, 0, 4, 8, 9, 25, 26, 27, 31, 31]
        with self.assertRaisesRegex(ValueError, "incomplete reply"):
            validate(literal(self.original[:-10] + bytes(late)))

    def test_reject_broken_routes_with_a_good_checksum(self):
        self.assertEqual(validate(self.reply), validate(literal(self.original)))
        for idx, byte in [(0, 2), (1, 0), (2, 33), (SIZE, 15), (SIZE+1, 0xff),
                          (SIZE+9, 11), (-10, 255), (-2, 15)]:
            original = bytearray(self.original)
            self.assertNotEqual(original[idx], byte)
            original[idx] = byte
            with self.subTest(idx=idx), self.assertRaises(ValueError):
                validate(literal(bytes(original)))
        with self.assertRaisesRegex(ValueError, "both pens"):
            validate(literal(self.original[:3] + b"\x55"*528 + self.original[SIZE:]))
        with self.assertRaisesRegex(ValueError, "file length"):
            validate(bytes(MAX+1))
        with self.assertRaises(ValueError):
            decode(self.r + "=")

    def test_every_reported_branch_is_checked(self):
        line = f"0 {self.raw.hex()} 0 {self.q} {self.r} "
        with self.assertRaisesRegex(ValueError, "missing routes"):
            report([line+json.dumps(self.masks)])
        for i in range(len(self.masks)):
            for col in range(2):
                forged = [pair.copy() for pair in self.masks]
                forged[i][col] ^= 1 << (i + col)
                with self.subTest(i=i, col=col), self.assertRaisesRegex(ValueError, "takeover"):
                    report([line+json.dumps(forged)])
