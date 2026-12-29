"""The same 64 pixels are read independently from the WebGL capture."""
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
from unittest import TestCase
import zlib

from tools.postmark_check import HEADER, LIMIT, Reader, stars, unpack, verify, window_grid


def number(n):
    if n < 128:
        return bytes([n])
    return bytes([(n & 127) | 128]) + number(n >> 7)


def frame(body):
    return HEADER + struct.pack("<I", zlib.crc32(body)) + body


def doc(rows):
    raw = number(len(rows)) + b"".join(k + number(len(x)) + x for k, x in rows)
    return frame(number(len(raw)) * 2 + raw)


def profile(seconds, seed=7):
    prefs = struct.pack("<Bff??f??", 4, 0.8, 0.7, True, False, 1.0, False, False)
    payload = prefs + bytes([seed]) + bytes(6) + struct.pack("<d", seconds)
    return b"PROF", doc([(b"PROF", payload)])


class PostmarkTests(TestCase):
    def test_first_empty_journey_matches_the_64_cell_capture(self):
        basic = [(b"PASS", b"\x01"), profile(0)]
        first = stars(doc(basic), 1)
        self.assertEqual(first[0], "9734af06552779c5")
        self.assertEqual(first[:2], stars(doc([profile(27.5), basic[0]]), 1)[:2])
        self.assertNotEqual(first[0], stars(doc([basic[0], profile(0, 8)]), 1)[0])
        with self.assertRaisesRegex(ValueError, "时间"):
            stars(doc([basic[0], profile(float("nan"))]), 1)

    def test_native_grid_orientation_brightness_and_size(self):
        w, h = 640, 360
        info = dict(width=w, height=h, x=w//2-247, y=h//2-136)
        pixels = bytearray(3*w*h)
        for n in (0, 10, 61):
            x = round(w/2 - 156 + (n%8-3.5)*17.63)
            y = round(h/2 + 5 + (n//8-3.5)*17.63)
            pos = 3*(y*w + x)
            pixels[pos:pos+3] = b"\xb0\xec\xfe"
        self.assertEqual(window_grid(pixels, info), "8020000000000004")
        pixels[pos:pos+3] = b"\x96"*3
        with self.assertRaisesRegex(ValueError, "窗口明暗"):
            window_grid(pixels, info)
        with self.assertRaisesRegex(ValueError, "窗口坐标"):
            window_grid(pixels, dict(info, y=17))
        with self.assertRaisesRegex(ValueError, "窗口像素"):
            window_grid(pixels[3:], info)

    def test_duplicate_corruption_overflow_and_trailing_bytes(self):
        self.assertEqual(Reader(number(2**64-1)).number(), 2**64-1)
        for invalid in (b"\x80\x00", number(2**64), b"\x80"*12, b"\x83"):
            with self.assertRaises(ValueError):
                Reader(invalid).number()
        good = doc([(b"STAR", bytes(11))])
        self.assertEqual(unpack(good), {b"STAR": bytes(11)})
        # Copy ten zeroes using distance 1, even though there is only one literal zero.
        self.assertEqual(unpack(frame(b"\x11\x07\x01STAR\x0b\0\x0a\x01\0")), unpack(good))
        for payload in [
            doc([profile(1), profile(2)]),
            frame(number(LIMIT+1)),
            good[:10], good+b"#", frame(good[9:]+b"#"),
            frame(b"\x09\x01Q\x08\x02\0"), frame(b"\x09\x01Q\x09\x01\0"),
            frame(b"\x09\x01Q\x05\x00\0")
        ]:
            with self.assertRaises(ValueError):
                unpack(payload)

    def test_reject_stale_screens_even_if_their_marks_agree(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "native").mkdir()
            rows = [(b"PASS", b"\x17")] + [(f"S{i:03}".encode(), bytes([i])) for i in range(12)]
            rows.append((b"LENS", bytes.fromhex("01 05 02 08 01 c4 ff 56 01 10 01 05 08 c6 ff")))
            old_trip = doc([(b"PASS", b"\x16"), *rows[1:-1], profile(2)])
            self.assertEqual(len(stars(old_trip, 22)[1]), 13)
            with self.assertRaisesRegex(ValueError, "第 23 版"):
                stars(old_trip)
            extras = [(b"DRF1", bytes(200)), (b"NOTE", bytes(1))]
            old = doc([profile(21)] + rows)
            new = doc([profile(25)] + rows + extras)
            after = doc([profile(28)] + rows + extras)
            (root/"journey.infinity").write_bytes(old)
            (root/"native/infinity-journey.infinity").write_bytes(new)
            (root/"reexport.infinity").write_bytes(after)

            def shown(body):
                code = stars(body)[0]
                return dict(code=code, visible=code)

            report = dict(sentMark=shown(old), nativeIn=shown(old), nativeOut=shown(new),
                          previewMark=shown(new), returnedMark=shown(after))
            verify(root, report, [25, 28])
            changed = doc([profile(21)] + rows[:-1] + [(b"LENS", rows[-1][1][:-1] + b"\0")])
            (root/"journey.infinity").write_bytes(changed)
            with self.assertRaisesRegex(ValueError, "底片"):
                verify(root, report, [25, 28])
            (root/"journey.infinity").write_bytes(old)
            for key in report:
                with self.assertRaisesRegex(ValueError, "文件与画面"):
                    verify(root, dict(report, **{key: shown(doc(rows + [profile(26, 9)]))}), [25, 28])
            with self.assertRaisesRegex(ValueError, "重寄"):
                verify(root, report, [24, 28])
            (root/"reexport.infinity").write_bytes(doc([profile(28, 9)] + rows + extras))
            with self.assertRaisesRegex(ValueError, "重寄"):
                verify(root, report, [25, 28])
