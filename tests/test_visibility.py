"""Negative fixtures for a foreground → Wiki → foreground observation."""
from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from tools.evidence import visibility


def sample():
    def event(ms, n, state="visible", **extra):
        return dict(when=ms, submitted=n, state=state, **extra)

    return dict(schema="infinity-visibility/1", build="0.0.1 · 1234567", errors=[],
                touches=[dict(name=name, events=[
                    dict(type="pointerdown", stamp=1+i*200, seen=3+i*200, trusted=True, id=1, kind="touch"),
                    dict(type="pointerup", stamp=91+i*200, seen=93+i*200, trusted=True, id=1, kind="touch")
                ]) for i, name in enumerate(("set", "rates", "pace-toggle", "back", "back", "set", "rates"))],
                start=event(0, 3), end=event(13000, 31), away=event(10100, 17, "hidden"),
                first=[event(100, 4), event(2000, 16)],
                second=[event(10800, 18), event(12600, 29)],
                changes=[event(2100, 17, "hidden", trusted=True), event(10600, 17, trusted=True)],
                record=dict(active=True, bad=False, scene="home", backend="Gl",
                            seconds=3, pictures=21, peak=210000))


class TestVisibility(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.source = self.root / "endurance/tabs/visibility.json"
        self.source.parent.mkdir(parents=True)

    def check(self, data):
        self.source.write_text(json.dumps(data))
        visibility(self.root, self.root, "0.0.1", "1234567890")
        self.assertEqual((self.root/"visibility.json").read_bytes(), self.source.read_bytes())

    def test_accepts_two_real_segments_and_a_complete_cut(self):
        self.check(sample())

    def test_cannot_hide_an_intervening_submission_or_replace_a_browser_event(self):
        for group, field, bad in (("away", "submitted", 18), ("away", "state", "visible"),
                                  ("hide", "trusted", False), ("show", "when", 9000),
                                  ("show", "trusted", 1), ("show", "submitted", 18),
                                  ("second", "submitted", 27), ("first", "when", 500)):
            data = sample()
            items = dict(data, hide=data["changes"][0], show=data["changes"][1],
                         first=data["first"][1], second=data["second"][0])
            items[group][field] = bad
            with self.subTest(group=group, field=field), self.assertRaises(ValueError):
                self.check(data)

    def test_hold_cancel_and_crossed_pointers_are_not_short_taps(self):
        for key, value in (("id", 2), ("trusted", 1), ("kind", "mouse"), ("type", "pointercancel"),
                           ("stamp", 1), ("stamp", 601), ("seen", 0)):
            data = sample()
            data["touches"][0]["events"][1][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.check(data)
        data = sample()
        del data["touches"][3]
        with self.assertRaises(ValueError):
            self.check(data)

    def test_foreground_interval_cannot_include_background_time(self):
        original = sample()
        for key, value in (("active", False), ("bad", True), ("seconds", 12), ("peak", 8500000),
                           ("scene", "settings"), ("backend", "softbuffer"), ("pictures", 29)):
            data = deepcopy(original)
            data["record"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.check(data)

    def test_different_build_and_script_errors_are_rejected(self):
        for change in ({"build": "0.0.1 · 1234568"}, {"errors": ["lost context"]}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.check(dict(sample(), **change))
