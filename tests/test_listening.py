"""Challenge the measurement, audio, and desktop validators independently."""
import copy
import hashlib
from pathlib import Path
import struct
import tempfile
import unittest
import wave

from benchmarks.aural import RATE, verify_tracks
from benchmarks.listening import verify_packet
from tools.sonar_check import path, signature, validate


class TestListening(unittest.TestCase):
    def test_packets_are_bound_to_both_ears_and_only_two_voices(self):
        stamps = [0]*6 + [123, 89]
        data = struct.pack("<4B7f36x", 2, 10, 9, 6, .88, .615, -.8, .425, .445, .8, .425)
        self.assertEqual(verify_packet(data, stamps), [21380, 21360])
        for i in range(4, 68, 4):
            damaged = bytearray(data)
            struct.pack_into("<f", damaged, i, .125)
            with self.subTest(field=i), self.assertRaises(ValueError):
                verify_packet(damaged, stamps)
        for record in ([0]*6+[89, 123], [1]*6+[123, 89], [0]*6+[123, 90]):
            with self.assertRaises(ValueError):
                verify_packet(data, record)

    def test_pcm_checks_even_after_the_recorded_digest_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            dest = root / "pair.wav"
            track = dict(file=dest.name, adjust=1, order=["ring"], sampleRate=RATE, seconds=4/RATE)
            events = {"ring": dict(frames=4, peak=[768/32767, 256/32767])}

            def inspect(buf):
                dest.write_bytes(buf)
                track["sha256"] = hashlib.sha256(buf).hexdigest()
                return verify_tracks(root, [track], {dest.name: ["ring"]}, events, {"ring": [1, 2]})

            with wave.open(str(dest), "wb") as w:
                w.setparams((2, 2, RATE, 4, "NONE", ""))
                pcm = struct.pack("<8h", 0, 0, -768, 0, 32, 256, 0, 0)
                w.writeframes(pcm)
            buf = dest.read_bytes()
            self.assertEqual(inspect(buf)["ring"], hashlib.sha256(pcm).hexdigest())
            for i in (-16, -12, -10, -6):
                wrong = bytearray(buf)
                struct.pack_into("<h", wrong, len(buf)+i, -64)
                with self.subTest(sample=i), self.assertRaises(ValueError):
                    inspect(wrong)
            with self.assertRaises(ValueError):
                inspect(buf[:-2])

    def test_desktop_uses_visible_stamps_and_rejects_shortcuts(self):
        origin = [0]*4
        site = [1, -1, 0, -1]
        signal = signature(site)
        states = dict(
            plane=dict(stage=0, book=0, mask=0, hunt=None),
            connected=dict(mask=85, stage=1, marked=False, groups=81, book=0, unique=True),
            marked=dict(mask=85, stage=1, marked=True, groups=81, book=1, hunt=None),
            signal=dict(playing=0, sites=[origin], time=[signal, signature(origin)],
                        hunt=dict(round=1, attempts=0, verdict=-1, filter=-1, lit=81)),
            replay=dict(playing=1, sites=[site], time=[signal]*2),
            another=dict(sites=[site], playing=0, book=1, time=[signature(origin), signal],
                         hunt=dict(round=2, attempts=0, verdict=-1, filter=-1, lit=81)),
            leave=dict(stage=1, mask=85, unique=True, book=1, marked=True, hunt=None))
        for i, mask in enumerate([0, 1, 5, 21]):
            states["place-"+str(2*i)] = dict(stage=1, count=i, mask=mask, unique=False, hunt=None,
                                              groups=[1, 12, 27, 54][i])
        for j, (_, p, count) in enumerate(path(signal)):
            states["move-"+str(j)] = dict(mask=85, sites=[p], time=[signal, signature(p)],
                                          hunt=dict(round=1, attempts=0, verdict=-1, filter=6, lit=count))
        self.assertEqual(p, site)
        states["located"] = dict(time=[signal]*2, sites=[site], book=1,
                                 hunt=dict(round=1, attempts=1, verdict=1, filter=6, lit=count))
        self.assertEqual([ctrl for _, ctrl in validate(states) if ctrl.startswith("ear-axis:")],
                         ["ear-axis:"+c for c in "01133"])
        for key, attr, value in [
                ("signal", "sites", [origin, site]), ("move-2", "time", [signal]*2),
                ("located", "sites", [origin]), ("another", "time", [signal]*2),
                ("another", "time", [[0]*8, signal]), ("signal", "time", [[0]*8, signature(origin)])]:
            damaged = copy.deepcopy(states)
            damaged[key][attr] = value
            with self.subTest(shot=key), self.assertRaises(ValueError):
                validate(damaged)
