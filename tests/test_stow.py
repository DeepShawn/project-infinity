"""Known examples of the transport grammar, including clipped operands."""
import unittest
from benchmarks.stow_verify import CHUNK, LANES, WASM, ZSTD, check_envelope, join, recover


class StowTests(unittest.TestCase):
    def test_two_sided_operands(self):
        # local.get 256, local.tee 38, i32.add, local.set 3
        self.assertEqual(join(bytes.fromhex("20 22 6a 21 03 26 02 80")),
                         bytes.fromhex("20 80 02 22 26 6a 21 03"))
        for op in (17, 19, *range(40, 63)):
            self.assertEqual(join(bytes([op, 32, 161, 34, 32, 7, 9])),
                             bytes([op, 32, 161, 34, 32, 9, 7]))
        for op in (67, 68):
            fixed = bytes([op]) + bytes([32]) * (4 if op == 67 else 8)
            self.assertEqual(join(fixed + bytes([32, 2, 9])), fixed + bytes([32, 9, 2]))
        for tail in [b"", bytes([32]), bytes([67, 32]), bytes([68, 32]), bytes([42, 255]),
                     bytes([34, 128]), bytes([17, 160, 32]), bytes([65, 255])]:
            self.assertEqual(join(tail), tail)

    def test_a_code_block_excludes_its_neighbours(self):
        # Code section begins at byte 12 and ends at byte 262144.
        n = 2 * CHUNK - 12
        head = bytes([10, 128 | (n & 127), 128 | ((n >> 7) & 127), n >> 14])
        lead = head + bytes([32]) * (CHUNK - 12)
        tail = bytes([0, 5, 32, 20, 21, 22, 23])
        block = bytes([32]) + bytes(CHUNK - 2) + bytes([8])
        expected = WASM + lead + bytes([32, 8]) + bytes(CHUNK - 2) + tail
        self.assertEqual(recover(LANES + lead + block + tail), (expected, 1))
        self.assertEqual(recover(expected), (expected, 0))

    def test_reject_unrecognised_or_incomplete_input(self):
        for item in [b"", LANES, LANES[:4] + bytes([2, 0, 0, 0]), LANES + b"\x0a\x01",
                     LANES + bytes([10, 128]), LANES + bytes([10, 255, 255, 255, 255, 127]),
                     LANES + bytes([10, 0, 10, 0]), ZSTD + bytes([0, 81]) + bytes(9)]:
            with self.assertRaises(ValueError):
                recover(item)

    def test_only_one_bounded_zstandard_frame(self):
        single = ZSTD + bytes([32, 8, 65, 0, 0]) + WASM
        normal = ZSTD + bytes([0, 80, 65, 0, 0]) + WASM
        repeat = ZSTD + bytes([0, 80, 67, 0, 0, 23])
        for frame in (single, normal, repeat):
            check_envelope(frame)
            for v in [frame + single, frame[:-1], frame + b"\0"]:
                with self.assertRaises(ValueError):
                    check_envelope(v)
        for bad in [*range(1, 32), 224]:
            with self.assertRaises(ValueError):
                check_envelope(ZSTD + bytes([bad]) + normal[5:])
        for bad in [bytes([71, 0, 0]), bytes([9, 0, 16]), bytes([64, 0, 0])]:
            with self.assertRaises(ValueError):
                check_envelope(normal[:6] + bad + WASM)
        with self.assertRaises(ValueError):
            check_envelope(ZSTD + bytes([160, 1, 0, 16, 0, 1, 0, 0]))
