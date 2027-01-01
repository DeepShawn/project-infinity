"""Exercise the independent two-sheet checker, including corrupt paths."""
from pathlib import Path
import base64
import json
import re
import unittest

from benchmarks.inkwalk import check, counts, forest, reach, wells
from tools.guide import BOOK
from tools.postmark_check import unpack


def drawing():
    return bytes([1, 0, 0]) + bytes([255])*528


def full():
    surface = drawing()
    area = counts(surface)
    edges = forest(area)
    shafts = wells(area)
    edges.update((x, x+16) for x in shafts)
    parents = reach(edges)
    masks = [0]*32
    for a, b in edges:
        masks[a] |= {1: 1, 4: 2, 16: 4}[b-a]
    path = [15]
    while path[0]:
        path.insert(0, parents[path[0]])
    return ["256", surface.hex(), *sum(area, []), *masks, *shafts, *path]


class WalkTests(unittest.TestCase):
    def test_clean_data_uses_two_wells(self):
        _, _, ports, path = check(" ".join(map(str, full())))
        self.assertEqual([0, 15], [path[0], path[-1]])
        self.assertTrue(all(x in path and x+16 in path for x in ports))

    def test_empty_ink_wrong_layout_and_truncation(self):
        for sample in (drawing()[:-1], drawing()+b"!", bytes(531), bytes([2])+drawing()[1:],
                       bytes([1, 1, 2])+drawing()[3:], bytes([1, 2, 0])+bytes([0x55])*528):
            with self.subTest(header=sample[:3]), self.assertRaises(ValueError):
                counts(sample)

    def test_a_single_changed_border_passage_or_step_is_rejected(self):
        row = full()
        for index in (2, 4, 5, 8, 113, 114, 120, 145, 146, 147, 148, -1):
            wrong = row[:]
            wrong[index] ^= 1
            with self.subTest(index=index), self.assertRaises(ValueError):
                check(" ".join(map(str, wrong)))

    def test_comet_in_the_guide_has_a_walkable_answer(self):
        # Rebuild the streets from the published link. No screenshot or stored
        # graph is needed to find the path from the paint to the exit.
        chapter = BOOK.read_text("utf-8").split("\nA\tinkwalk\t", 1)[1].split("\nA\t", 1)[0]
        card, = [s for s in chapter.splitlines() if s.startswith("W\t")]
        _, code, label = card.split("\t")
        self.assertIn("打开流星来信", label)
        body = base64.b64decode(code, altchars=b"-_", validate=True)
        self.assertEqual(336, len(body))
        blocks = unpack(body, header="∞W".encode()+b"\x01")
        self.assertEqual({b"INK2"}, set(blocks))
        surface = blocks[b"INK2"]
        self.assertEqual(bytes((1, 0, 1)), surface[:3])
        area = counts(surface)
        self.assertEqual([1026, 858], [3*sum(cell[i] for cell in area) for i in (0, 1)])
        roads = forest(area)
        roads.update((i, i+16) for i in wells(area))
        parents = reach(roads)
        path = [15]
        while path[0] != 0:
            path.insert(0, parents[path[0]])
        step = {4: "北", -4: "南", 1: "东", -1: "西", 16: "换层", -16: "换层"}
        expected = [step[b-a] for a, b in zip(path, path[1:])]
        self.assertEqual(14, len(expected))
        self.assertEqual(2, expected.count("换层"))
        hint = chapter.split("!\t流星来信怎么走？", 1)[1].split("\nE", 1)[0]
        self.assertIn("1,884 颗墨点", hint)
        directions = hint.replace("向北两步", "北、北")
        self.assertEqual(expected, re.findall("换层|[东西南北]", directions))

    def test_double_signature_in_the_guide(self):
        root = Path(__file__).resolve().parents[1]
        data = json.loads((root / "docs/benchmark/inkwalk-0.50.0/layouts.json").read_bytes())
        sample = data["double_signature"]
        self.assertEqual([0, 4, 8, 9, 25, 26, 27, 23, 7, 11, 15], sample["path"])
        self.assertEqual([9, 7], sample["shafts"])
        self.assertEqual(386, sum(data["lengths"].values()))
        self.assertEqual(data["cases"] * 32, data["face_masks"])
        self.assertIn("北、北、东、换层", (root / "platforms/web/wiki.html").read_text())
