"""Independent negative controls for the terrain readback receipt."""
import unittest
from benchmarks.quarters import verify


# Reduced transcripts of the fixed camera test. CI verifies the actual logs.
GPU = """{api} / llvmpipe
quarters GPU 13000 loaded 49 whole 4 kept 4 full 4 indices 27648 -> 27648
height 13000, omitted 45/49, colors 2164, changed pixels 0
quarters GPU 720 loaded 49 whole 21 kept 21 full 15 indices 145152 -> 122688
height 720, omitted 28/49, colors 6341, changed pixels 0
quarters GPU 2300 loaded 49 whole 10 kept 10 full 7 indices 69120 -> 60480
height 2300, omitted 39/49, colors 5519, changed pixels 0
diagonal GPU mask 6 terrain 16613 changed 0
diagonal GPU mask 9 terrain 6176 changed 0
test result: ok. 1 passed; 0 failed; 0 ignored
"""
CPU = """quarters CPU 13000 loaded 49 whole 4 kept 16 colours 334 changed 0
quarters CPU 720 loaded 49 whole 21 kept 71 colours 1842 changed 0
quarters CPU 2300 loaded 49 whole 10 kept 35 colours 2080 changed 0
quarters CPU 90 loaded 49 whole 15 kept 46 colours 1177 changed 0
quarters CPU 50000 loaded 49 whole 16 kept 64 colours 282 changed 0
quarters CPU 300000 loaded 49 whole 28 kept 104 colours 285 changed 0
diagonal CPU mask 6 terrain 12160 changed 0
diagonal CPU mask 9 terrain 2359 changed 0
test result: ok. 1 passed; 0 failed; 0 ignored
"""


class CheckQuarters(unittest.TestCase):
    def setUp(self):
        self.logs = {"vulkan": GPU.format(api="Vulkan"), "gl": GPU.format(api="Gl")}

    def test_match_submitted_parts(self):
        result = verify(self.logs, CPU)
        self.assertEqual(result["paper"][720][2], 71)
        self.assertEqual(result["indices"][720][-1], 71*1728)
        self.assertEqual(len(result["gl"]), 3)
        self.assertEqual(len(result["paper"]), 6)
        self.assertEqual(result["diagonal"]["vulkan"][6], [16613, 0])
        self.assertEqual(result["diagonal"]["paper"][9], [2359, 0])

    def test_reject_wrong_view_or_adapter(self):
        for old, new in [("Gl /", "Vulkan /"), ("GPU 720", "GPU 2300"),
                         ("height 720", "height 721"), ("omitted 28", "omitted 27"),
                         ("changed pixels 0", "changed pixels 1"),
                         ("colors 2164", "colors 1"), ("ok.", "FAILED.")]:
            with self.subTest(old=old), self.assertRaises(ValueError):
                verify({**self.logs, "gl": self.logs["gl"].replace(old, new)}, CPU)

    def test_reject_invalid_or_different_draw(self):
        for old, new in [("122688", "122687"), ("122688", "124416"),
                         ("145152", "122688"), ("full 15", "full 21"),
                         ("kept 21", "kept 22"), ("kept 21", "kept 13")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                verify({**self.logs, "gl": self.logs["gl"].replace(old, new)}, CPU)

    def test_reject_missing_blank_or_changed_diagonal(self):
        for old, new in [("GPU mask 6", "GPU mask 9"), ("GPU mask 9", "CPU mask 9"),
                         ("terrain 6176", "terrain 0"), ("terrain 6176", "terrain 49153"),
                         ("16613 changed 0", "16613 changed 1")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                verify({**self.logs, "gl": self.logs["gl"].replace(old, new)}, CPU)
        for old, new in [("CPU mask 9", "CPU mask 6"), ("terrain 12160", "terrain 1"),
                         ("2359 changed 0", "2359 changed 1")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                verify(self.logs, CPU.replace(old, new))

    def test_reject_paper_mismatch(self):
        for old, new in [("changed 0", "changed 1"), ("kept 71", "kept 70"),
                         ("kept 46", "kept 61"), ("CPU 90 ", "CPU 95 "),
                         ("colours 1842", "colours 1"), ("ok.", "FAILED.")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                verify(self.logs, CPU.replace(old, new))
