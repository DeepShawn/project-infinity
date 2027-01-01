"""Replay the Wiki letter from its ink. Reject wrong appointments even when
both tiles are valid and the route still goes through the correct wells."""
import base64
import copy
import unittest

from benchmarks.inkshadow import inspect, report, street
from tools.guide import BOOK
from tools.postmark_check import unpack


class ShadowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        chapter = BOOK.read_text("utf-8").split("\nA\tinkwalk\t", 1)[1].split("\nA\t", 1)[0]
        card, = [s for s in chapter.splitlines() if s.startswith("W\t")]
        code = card.split("\t")[1]
        body = base64.b64decode(code, altchars=b"-_", validate=True)
        cls.ink = unpack(body, header="∞W".encode()+b"\x01")[b"INK2"]
        cls.graph = street(cls.ink)
        cls.path = [0, 4, 8, 9, 25, 24, 20, 16, 17, 18, 22, 23, 7, 11, 15]
        cls.answer = [0, 4, 8, 9, 9, 25, 24, 20, 16, 17, 18, 22, 23, 27, 31]
        cls.record = [0, 1, cls.path, [[4, 9], [14, 31]], cls.answer]

    def test_wiki_comet_has_two_contacts_at_the_printed_times(self):
        self.assertEqual(self.path, self.graph[2])
        _, layers = inspect(self.graph, 0, self.record)
        self.assertIn(0, layers[1])
        self.assertNotIn(0, layers[2])
        self.assertEqual({9}, layers[4])
        self.assertEqual({31}, layers[14])
        page = BOOK.read_text("utf-8").split("\nA\tinkshadow\t", 1)[1].split("\nA\t", 1)[0]
        self.assertIn("第 4 拍接住金星", page)
        self.assertIn("第 14 拍", page)
        self.assertEqual(2, page.count("\n!\t"))

    def test_real_detour_and_a_different_wait(self):
        slower = [0, 3, [0, 4]+self.path, [[6, 9], [16, 31]], [0, 0]+self.answer]
        _, layers = inspect(self.graph, 1, slower)
        self.assertEqual({9}, layers[6])
        self.assertEqual({31}, layers[16])
        with self.assertRaisesRegex(ValueError, "lost footsteps"):
            inspect(self.graph, 1, self.record)

    def test_forged_records(self):
        for index, fake in [
            (0, 2), (1, 2), (1, True), (2, self.path[:-1]),
            (3, [[4, 9], [12, 23]]), (3, [[5, 9], [14, 31]]),
            (3, [[4, 25], [14, 31]]), (3, [[4, 9]]),
            (4, self.answer[:-1]), (4, self.path), (4, [0]*15), (4, self.answer+[31]),
        ]:
            with self.subTest(index=index, fake=fake), self.assertRaises(ValueError):
                q = copy.deepcopy(self.record)
                q[index] = fake
                inspect(self.graph, 0, q)
        # A leap from 0 to 8 is ahead of schedule but crosses a wall.
        for wrong in (-1, 8, True, 32):
            q = copy.deepcopy(self.record)
            q[4][1] = wrong
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                inspect(self.graph, 0, q)

    def test_incomplete_or_reordered_streams(self):
        for rows in ([], ["0 00 0 []"], ["0 00 1 []"], ["0 00 0 "+(" " * 2048)]):
            with self.assertRaises(ValueError):
                report(rows)
