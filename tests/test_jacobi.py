"""The rotating and inertial solutions must agree on events and state."""
from copy import deepcopy
from csv import DictReader
from io import StringIO
from math import cos, sin, hypot
from unittest import TestCase

from benchmarks.jacobi import compare
from tools.narrows_check import END, TIMES, independent, inspect_course


class Crossing(TestCase):
    @classmethod
    def setUpClass(cls):
        cls.orbit = independent()

    def test_every_departure_has_a_unique_endpoint(self):
        self.assertEqual(set(self.orbit), {(s,a) for s in range(60,125,2) for a in range(0,360,5)})
        counts = [0,0,0,0]
        for q in self.orbit.values():
            slot = int(q["end"])
            counts[slot] += 1
            x,y = float(q["x"]),float(q["y"])
            self.assertAlmostEqual((float(q["time"]),hypot(x+.2,y),hypot(x-.8,y),hypot(x,y))[slot],
                                   (6,.09,.056,1.48)[slot],places=10)
            for field in ("gate","fly","exit","left","back","visit"):
                self.assertTrue(0 <= float(q[field]) <= float(q["time"]))
        self.assertEqual(counts,[459,1425,351,141])

    def test_a_reversed_velocity_or_reflected_event_is_detected(self):
        row = self.orbit[86,5]
        t = float(row["time"])
        x,y,u,v = (float(row[k]) for k in ("x","y","u","v"))
        q = dict(speed=86,angle=5,duration=t,t=t,end=END[int(row["end"])],running=False,
                 gates=[True,True,False],times=[float(row[k]) for k in TIMES],rotating=[x,y,u,v],
                 level=.24**2+.12**2+1.6/hypot(.44,.12)+.4/hypot(.56,.12)-.86**2,drift=0.)
        def inertial(d):
            x,y,u,v = d["rotating"]
            c,s = cos(d["t"]), sin(d["t"])
            d["inertial"] = [c*x-s*y,c*y+s*x,c*(u-y)-s*(v+x),s*(u-y)+c*(v+x)]
            return d
        inspect_course(inertial(q),self.orbit)
        for change,why in [
            (dict(rotating=[x,y,-u,v]),"endpoint u"),
            (dict(t=q["times"][0]),"direction or boundary"),
            (dict(gates=[True]*3),"critical levels"),
            (dict(times=[0]+q["times"][1:]),"crossing gate"),
            (dict(t=0.),"heading"),
            (dict(end="Moon"),"end"),
        ]:
            with self.assertRaisesRegex(ValueError,why):
                inspect_course(inertial(dict(q, **change)),self.orbit)
        drift = deepcopy(q)
        drift["inertial"][2] += .001
        with self.assertRaisesRegex(ValueError,"inertial"):
            inspect_course(drift,self.orbit)

    def test_the_comparison_cannot_drop_a_crossing_or_change_an_end(self):
        q = self.orbit[60,0]
        def rows(d):
            return DictReader(StringIO(",".join(d)+"\n"+",".join(d.values())+"\n"))
        for field,bad in [("gate","1e-12"),("end","0"),("drift","1e-8"),("v","NaN"),("speed","62")]:
            obs = dict(q,drift="0")
            obs[field] = bad
            with self.assertRaises(AssertionError) as error:
                compare(rows(obs),rows(q))
            self.assertIn("(60, 0)",str(error.exception))
