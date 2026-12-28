"""Deliberately perturb analytical fixtures. The release check also re-reads real windows and PCM."""
import copy
import struct
import unittest

from benchmarks.aural import verify_strike
from tools.acoustic_check import validate


def ear(heading, count):
    pan = heading / 90
    return dict(mark=0, guide=False, solo=3 if count else 0, yaw=heading, pulses=count, stretch=1,
                image=[0, 6, 12, 9, 36], length=[0, 8, 8, 16, 16], hops=[0, 1, 1, 2, 2],
                time=[n / 343 for n in (0, 8, 8, 16, 16)], pan=[0, -pan, pan, -pan, pan])


class TestAcousticCheck(unittest.TestCase):
    def test_selector_must_leave_time_and_path_unchanged(self):
        def reading(a):
            return dict(tick=13, hash="abcd" * 4, meter=dict(ear=a))
        steps = {"meter": reading(None), "return": reading(None), "mix": reading(ear(0, 0)),
                 "selected": reading(ear(0, 1)), "right": reading(ear(90, 2)),
                 "middle": reading(ear(0, 3)), "left": reading(ear(-90, 4))}
        validate(steps)
        for field, value in (("time", [0] * 5), ("yaw", 0), ("solo", 0), ("pulses", 3),
                             ("pan", [0] * 5), ("image", [0, 6, 12, 16, 16])):
            altered = copy.deepcopy(steps)
            altered["right"]["meter"]["ear"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate(altered)
        for field, value in (("tick", 14), ("hash", "e" * 16)):
            altered = copy.deepcopy(steps)
            altered["return"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate(altered)

    def test_single_path_keeps_the_original_gain_and_both_onsets(self):
        a = ear(90, 2)
        a["solo"] = 2
        shot = dict(name="left-ear", ear=a, rate=48000, onset=[1120, 1145])
        gain = [0.74**k / (1 + (d / 5)**2) for d, k in zip(a["image"], a["hops"])]
        voice = 1.2 * gain[1] / sum(gain)
        packet = bytearray(struct.pack("<4Bf", 2, 10, 9, 6, .76))
        for i in range(5):
            packet.extend(struct.pack("<fff", a["time"][i], a["pan"][i], voice if i == 1 else 0))
        self.assertEqual(verify_strike(shot, packet), [1120, 1145])
        for position, value in ((16, .01), (20, 0.), (24, 1.), (28, 1.2), (40, 1e-15), (52, float("nan"))):
            changed = bytearray(packet)
            struct.pack_into("<f", changed, position, value)
            with self.subTest(field=position), self.assertRaises(ValueError):
                verify_strike(shot, changed)
        with self.assertRaises(ValueError):
            verify_strike(dict(shot, onset=[1145, 1120]), packet)
        with self.assertRaises(ValueError):
            verify_strike(shot, packet[:-1])
