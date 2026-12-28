"""Reject swapped ears, lost samples and ill-conditioned hypotheses."""
import math
import struct
import unittest
from io import StringIO

from benchmarks.hydrophones import align, command, compare, samples
from benchmarks.undertow import PAD, TICKS, quantize, row, solve
from tools.undertow_check import peak


class HydrophoneTests(unittest.TestCase):
    def test_protection_and_clock_direction_at_both_limits(self):
        data = [0.] * (TICKS * 2)
        data[:2] = [1., -.5]
        data[-2:] = [.25, -1.]
        for bias in (-PAD, -5, 0, 4, PAD):
            raw = quantize(data, bias)
            self.assertEqual(len(raw)*2, 640)
            self.assertEqual(align(raw, bias), [round(v*30000) for v in data])
            self.assertEqual(raw[2*PAD], 30000)
            self.assertEqual(raw[2*(PAD+bias)+1], -15000)
            if bias:
                self.assertNotEqual(align(raw, -bias), align(raw, bias))
        with self.assertRaisesRegex(ValueError, "rounding margin"):
            quantize([1., .5/30000]+[0.]*286, 0)

    def test_signed_samples_and_truncated_packets(self):
        pcm = [0]*288
        pcm[:4] = [-1, 1, -30000, 30000]
        self.assertEqual(command(pcm)[:11], bytes([2, 10, 11, 1, 2, 223, 212, 3, 224, 212, 3]))
        for invalid in (pcm[:-1], pcm + [0], [30001]*288):
            with self.assertRaises(ValueError):
                command(invalid)
        for invalid in ("pair 2 0", "pair 2\n", "single 2 0\n"):
            with self.assertRaisesRegex(ValueError, "invalid"):
                row(StringIO(invalid), "pair", 3)

    def test_inaudible_cut_or_lost_reverse_pass_fails(self):
        pcm = [0]*288
        pcm[4], pcm[81], pcm[-2] = 928, 23721, -21700
        output = b"".join(struct.pack("<h", sample) for _,sample in samples(pcm, 1.))
        self.assertEqual(compare(pcm, output, 1.)[0], 0)
        with self.assertRaisesRegex(ValueError, "Truncated"):
            compare(pcm, output[:-2], 1.)
        with self.assertRaisesRegex(ValueError, "waveform"):
            compare(pcm, output[:38400]+bytes(len(output)-38400), 1.)
        swapped = [pcm[i^1] for i in range(288)]
        with self.assertRaisesRegex(ValueError, "waveform"):
            compare(swapped, output, 1.)

    def test_conditional_fit_rejects_the_wrong_polarity(self):
        gram = [[1., .8], [.8, 1.]]
        norm = math.sqrt(1 + .25**2 + 2*.8*.25)
        first, second = (1+.8*.25)/norm, (.8+.25)/norm
        energy, score, ratio = solve([first, second], gram, [1., 1.], 0, 1)
        self.assertAlmostEqual(ratio, .25)
        self.assertAlmostEqual(score, 1.)
        self.assertLess(energy, .03)
        with self.assertRaisesRegex(ValueError, "polarity"):
            solve([second, .3], gram, [1., 1.], 0, 1)
        self.assertEqual(peak([None, .51]+[.1]*33), 1)
        for bars in ([.8]*34, [float("nan")]*35, [False]*35):
            with self.assertRaises(ValueError):
                peak(bars)
