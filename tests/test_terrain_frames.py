"""Negative controls for frame-cost reports. These samples do not enter benchmarks."""
import unittest
from benchmarks.terrain_frames import compare


def fixture():
    def recorded(slot, mode):
        old = slot == "before"
        trace = mode == "trace"
        count = 16 if trace else 24
        indices = 2*6912 if old else 5*1728
        entries = []
        for view in (3, 4):
            samples = []
            for i in range(count):
                stats = dict(backend="Gl", gpu="test", submitted=100+i, tier=0, terrain=3,
                             terrainDrawn=2, width=360, height=720)
                if not old:
                    stats.update(pieceLimit=8, pieces=5, terrainIndices=indices)
                row = dict(dt=i+1.0, frameMs=1.0, stats=stats)
                if trace:
                    row.update(patches=2, terrainIndices=indices,
                               draw={"main": dict(vertices=indices, calls=2, instances=2)})
                samples.append(row)
            view_data = dict(id=view, name=str(view), samples=samples, median=count/2, frame=1.0,
                             build=("0.50.0" if old else "0.51.0")+" · test")
            if trace:
                view_data.update(patches=2, terrainIndices=indices, vertices=indices)
            entries.append(view_data)
        return dict(browser="test", settings=dict(viewport=dict(width=360, height=720),
                                                 deviceScaleFactor=1, isMobile=True, hasTouch=True),
                    count=count, warmup=64, mode=mode, tier=0, entries=entries)

    return {slot+"-"+mode: recorded(slot, mode)
            for slot in ("before", "after") for mode in ("trace", "timing")}


class FrameReports(unittest.TestCase):
    def test_lower_median_and_nearest_rank(self):
        data = compare(fixture())
        self.assertEqual(data["after-timing"][4]["median_ms"], 12)
        self.assertEqual(data["after-timing"][4]["p90_ms"], 22)
        self.assertEqual(data["before-trace"][3]["indices"], 13824)
        self.assertEqual(data["after-trace"][3]["indices"], 8640)

    def test_one_lost_or_invalid_submission(self):
        for field, value in (("submitted", 110), ("tier", 1), ("backend", "Vulkan"),
                             ("width", 350), ("height", 700), ("terrainDrawn", 0),
                             ("pieceLimit", 13), ("pieces", 9), ("terrainIndices", 8641)):
            p = fixture()
            p["after-trace"]["entries"][1]["samples"][2]["stats"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare(p)

    def test_unmatched_build_and_conditions(self):
        for change in ({"browser": "different"}, {"warmup": 0}, {"count": 25}, {"tier": 2}):
            p = fixture()
            p["before-timing"].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                compare(p)
        for change in ({"build": "0.51.0 · other"}, {"name": "3"}, {"id": 3}):
            p = fixture()
            p["after-trace"]["entries"][1].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                compare(p)

    def test_mismatched_geometries_behind_unchanged_medians(self):
        # A different LOD in even one interval invalidates the pair. The
        # count of whole tiles reaching the new filter must match 0.50.
        for change in (dict(terrain=4), dict(pieceLimit=7), dict(pieceLimit=12),
                       dict(pieces=6, terrainIndices=10368)):
            p = fixture()
            p["after-timing"]["entries"][0]["samples"][0]["stats"].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                compare(p)
        for change in (dict(terrain=4), dict(pieceLimit=12), dict(pieces=6, terrainIndices=10368)):
            p = fixture()
            for row in p["after-timing"]["entries"][0]["samples"]:
                row["stats"].update(change)
            with self.subTest(all_samples=change), self.assertRaises(ValueError):
                compare(p)

    def test_observer_and_timer_stay_separate(self):
        for slot in ("before", "after"):
            for mode, field, value in (("trace", "terrainIndices", 42), ("trace", "patches", 1),
                                       ("timing", "draw", {}), ("timing", "patches", 2),
                                       ("timing", "dt", 0), ("timing", "frameMs", float("nan"))):
                p = fixture()
                p[slot+"-"+mode]["entries"][0]["samples"][5][field] = value
                with self.subTest(slot=slot, field=field), self.assertRaises(ValueError):
                    compare(p)

    def test_measured_draw_and_timing_summaries(self):
        for mode, field in (("trace", "terrainIndices"), ("trace", "vertices"), ("trace", "patches"),
                            ("timing", "median"), ("timing", "frame")):
            p = fixture()
            p["after-"+mode]["entries"][1][field] += 1
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare(p)
