"""A detour must preserve the lifted frame, not just the visible compass."""
from collections import Counter
from unittest import TestCase

from benchmarks.detour import solve
from tools.detour_check import check_flight


class Letters(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.signals, cls.groups = solve()

    def test_the_fourth_port_is_closed(self):
        orig = (1,3,4,16,21,0)
        signal = self.signals[orig]
        self.assertEqual(signal, (0,-24,-6,-48))
        possible = [p for p in self.groups[signal] if 3 not in p]
        self.assertEqual(possible, [(21,9,8,22,1,0)])
        self.assertEqual(self.signals[1,22,8,9,21,0], tuple(-x for x in signal))
        self.assertEqual(sum(3 not in p for p in self.signals), 2848)

    def test_every_composition_has_a_playable_outage(self):
        histogram = Counter()
        for source,signal in self.signals.items():
            count = sum(any(dark not in q for q in self.groups[signal]) for dark in source[:5])
            histogram[count] += 1
        self.assertEqual(histogram, {1:48, 3:384, 4:8, 5:3120})

    def test_a_lamp_cannot_be_substituted_for_a_route(self):
        s = dict(mail=True, test=True, sealed=True, guest=False, select=False,
                 source=[1,3,4,16,21,0], lost=3, warning=False,
                 steps=[21,9,8,22,1,0], port=0, count=6, kept=True, solved=True,
                 spin=[0,-24,-6,-48], power=[1,0])
        check_flight(s, s["steps"], "real")
        for replacement,why in [
            (dict(spin=[0,24,6,48]),"interference"),
            (dict(power=[1,1]),"lamps"),
            (dict(kept=False),"reply"),
            (dict(steps=s["source"]),"forbidden station"),
            (dict(steps=[1,22,8,9,21,0]),"completion"),
        ]:
            bad = dict(s, **replacement)
            with self.assertRaisesRegex(ValueError,why):
                check_flight(bad, bad["steps"], "altered")
