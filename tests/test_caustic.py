"""Independent checks for the off-axis elimination, shutter and optical log."""
from copy import deepcopy
from decimal import Decimal
from io import StringIO
import unittest

from benchmarks.caustic import HEADER, check, expose, mul, positive
from tools.caustic_check import inspect_plate, signal


class CameraTests(unittest.TestCase):
    def test_only_positive_roots_including_a_shared_split(self):
        # Under u=t/(1-t), the exact root u=1 lies on the first split.
        q = mul([-1, 3], [-1, 1], [-3, 1], [1, 1], [1, 2])
        recovered = sorted(positive(q))
        self.assertEqual(len(recovered), 3)
        for a, b in zip(recovered, [Decimal(1)/3, 1, 3], strict=True):
            self.assertLess(abs(a-b), Decimal("1e-23"))

    def test_circle_chord_and_reflection_in_the_axis(self):
        images = expose(1, 0, 0)
        self.assertEqual(len(images), 5)
        for (x, y, gain, tau), sign in zip(images[:2], [-1, 1], strict=True):
            self.assertAlmostEqual(x, .3, places=14)
            self.assertAlmostEqual(y, sign*.75**.5, places=14)
            self.assertAlmostEqual(gain, 25/12, places=13)
            self.assertEqual(tau, 0)
        self.assertAlmostEqual(sum(q[2] for q in images), 1, places=13)
        high = expose(1, -1, 9)
        low = expose(1, -1, -9)
        for (x, y, g, t), q in zip(high, low, strict=True):
            self.assertEqual((x, -y, g, t), q)

    def test_reject_a_missing_late_image_and_corrupt_observations(self):
        header = ",".join(HEADER) + "\n"
        first = list(expose(0, -32, -24)[0])

        def line(a, index=0):
            return header + f"0,-32,-24,{index}," + ",".join(map(str, a)) + "\n"

        with self.assertRaisesRegex(ValueError, "header"):
            check(StringIO("short\n"))
        for text in [header, line(first), line(first, 1)]:
            with self.assertRaisesRegex(ValueError, "absent or unordered"):
                check(StringIO(text))
        for i, name in enumerate(HEADER[4:]):
            for bad in (first[i]+.00001, float("inf"), float("nan")):
                with self.subTest(name=name, bad=bad):
                    row = first.copy()
                    row[i] = bad
                    with self.assertRaisesRegex(ValueError, "incorrect image.*" + name):
                        check(StringIO(line(row)))

    def test_triple_exposure_is_three_emissions_not_three_routes(self):
        images = expose(1, 5, 8)
        pulses = signal(86, 1)
        events = sorted(([i, j, t+4*path[3]] for i, (_, t) in enumerate(pulses)
                         for j, path in enumerate(images)), key=lambda e: e[2])
        v = dict(source=[1,5,8], images=images, pulses=pulses, events=events, duration=events[-1][2],
                 task=4, burn=[86,1], focus=1, edges=384, running=False, t=events[6][2],
                 lit=[[0,3],[2,0],[1,1]], ready=True, score=3)
        inspect_plate(v)
        # A fourth arrival from a different path but the same flyby.
        later = dict(v, t=events[7][2], lit=v["lit"]+[[1,2]])
        inspect_plate(later)
        for key, val in (("score",4), ("lit",v["lit"]), ("ready",False),
                         ("t",events[4][2]), ("edges",0), ("source",[1,4,8])):
            with self.subTest(key=key), self.assertRaises(ValueError):
                inspect_plate(dict(later, **{key:val}))
        for item in ["events", "pulses", "images"]:
            stale = deepcopy(v)
            stale[item][0], stale[item][1] = stale[item][1], stale[item][0]
            with self.subTest(item=item), self.assertRaisesRegex(ValueError, item):
                inspect_plate(stale)
