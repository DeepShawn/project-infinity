"""Release guardrails using inert fixtures. Actual signing requires an Apple runner."""
import datetime as dt
import hashlib
import json
from pathlib import Path
import re
import tempfile
import unittest
from zipfile import ZipFile

from tools.apple_profile import BUNDLE, options
from benchmarks.caustic import expose
from tools.evidence import android_packages, lens_proof, check_web_engine, endurance, ferry_trip, hashes, relay_trip, round_trip, version, web


class TravelReportTests(unittest.TestCase):
    def test_ferry_needs_a_new_flight_with_the_same_world_and_files(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            folder = root / "travel"
            native = folder / "native"
            native.mkdir(parents=True)
            path = folder / "ferry-trip.json"
            card, world = b"card", b"world" * 40
            (folder / "ferry.infinity").write_bytes(card)
            (native / "infinity-orbits.infinity").write_bytes(world)
            steps = []
            for name in ("open", "axis", "plus", "launch", "rendezvous", "station", "received", "choose",
                         "past", "resume", "both", "orbits", "laws", "export"):
                (native / (name + ".png")).write_bytes(name.encode())
                steps.append(dict(name=name, sha256=hashlib.sha256(name.encode()).hexdigest()))
            target = "abcde01234567890"
            source = dict(mode="author", tick=273, time=270, flying=True, success=False, course=2,
                          w=1.25, vw=3, line=1, gate=120, turn=1, hash=target)
            mail = dict(task=3, finished=True, playing=False, received=[1,2,0], passed=0, success=False,
                        sent=[145,195,245], arrivals=[290,270,280], focus=280, images=[166,243.5])
            chosen = dict(mail, selected=1, images=[144,195], focus=270)
            past = dict(tick=198, time=195, hash="0011223344556677", selected=1, dim=4,
                        lines=2, active=1, lever=0)
            report = dict(web=source, original=dict(target=target, mode="letter", ratio=2, index=3),
                          station=dict(source, task=3, received=[], finished=False),
                          webMail=mail, webPast=past, mail=mail, history=past, chosen=chosen, picked=chosen,
                          middle=dict(index=15, turn=0, flying=False),
                          forecast=dict(hash=target, ratio=0, success=False, flying=False),
                          arrived=dict(source, mode="letter", success=True, paused=True, passed=0),
                          reopened=dict(hash=target, tick=273, lines=2, active=1, twin=0, bodies=3, dim=4, lever=0),
                          steps=steps, sizes=dict(card=len(card), world=len(world)),
                          sha256=dict(card=hashlib.sha256(card).hexdigest(), world=hashlib.sha256(world).hexdigest()))
            path.write_text(json.dumps(report))
            self.assertIn(target, ferry_trip(root, root)[-1])
            for key, field, value, why in [
                ("web", "flying", False, "四维试飞"),
                ("original", "target", "0000000000000000", "初始条件"),
                ("forecast", "success", True, "预报"),
                ("arrived", "vw", -3, "原生飞行"),
                ("arrived", "passed", 1, "原生飞行"),
                ("reopened", "lines", 1, "历史"),
                ("webMail", "received", [0,1,2], "接收顺序"),
                ("mail", "images", [166,243.7], "跨端光路"),
                ("picked", "selected", 0, "第二封信"),
                ("history", "tick", 247, "进入的历史"),
                ("station", "finished", True, "收信站"),
                ("sizes", "card", 3, "文件长度"),
                ("sha256", "card", "a" * 64, "文件内容"),
            ]:
                path.write_text(json.dumps({**report, key: {**report[key], field: value}}))
                with self.subTest(key=key, field=field), self.assertRaisesRegex(ValueError, why):
                    ferry_trip(root, root)
            path.write_text(json.dumps(report))
            (native / "launch.png").write_bytes(b"other")
            with self.assertRaisesRegex(ValueError, "渡星截图"):
                ferry_trip(root, root)

    def test_relay_requires_real_displacement_and_unchanged_evidence(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            folder = root / "travel"
            (folder / "native").mkdir(parents=True)
            path = folder / "relay-trip.json"
            room = dict(tick=91, hash="1212121212121212", lives=2, guest=True,
                        paused=True, x=1, y=0, z=3, w=0)
            moved = dict(room, tick=140, hash="bbbbbbbbbbbbbbbb", x=3)
            steps = []
            for name in ("start", "checked", "handoff", "walk", "changed", "send"):
                evidence = name.encode()
                (folder / "native" / (name + ".png")).write_bytes(evidence)
                steps.append(dict(name=name, sha256=hashlib.sha256(evidence).hexdigest()))
            report = dict(web=room, verified=dict(room, verified=True), take=room, edited=moved,
                          reopened=dict(moved, verified=True, turns=1, forks=1), distance=2, steps=steps)
            path.write_text(json.dumps(report))
            self.assertIn(moved["hash"], relay_trip(root, root)[-1])
            for key, field, value, why in [
                ("verified", "verified", False, "原生重演"),
                ("take", "tick", 92, "原生重演"),
                ("take", "guest", False, "原生重演"),
                ("edited", "x", 1, "真实位移"),
                ("reopened", "forks", 0, "返回网页"),
                ("reopened", "hash", room["hash"], "返回网页"),
            ]:
                bad = {**report, key: {**report[key], field: value}}
                path.write_text(json.dumps(bad))
                with self.subTest(key=key), self.assertRaisesRegex(ValueError, why):
                    relay_trip(root, root)
            path.write_text(json.dumps(report))
            (folder / "native" / "handoff.png").write_bytes(b"edited")
            with self.assertRaisesRegex(ValueError, "窗口截图不匹配"):
                relay_trip(root, root)

    def test_cannot_certify_a_partial_trip_or_a_different_world(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "travel").mkdir()
            path = root / "travel" / "round-trip.json"
            with self.assertRaisesRegex(ValueError, "缺少双向迁移记录"):
                round_trip(root, root)
            names = ["incoming-stars", "incoming-stars-back", "preview", "imported", "course", "range", "third", "rain", "landed", "exit", "sky",
                     "world", "home", "draft", "echo", "post", "inbox", "outgoing-stars", "outgoing-stars-back", "export"]
            world = dict(hash="affeaffe01234567", bodies=3, tick=70, lever=0)
            record = dict(room=2, done=1, aim=[21, 35], neighbours=[True] * 4, mask=3, marked=True, solved=True,
                          ends=[11, 1], moments=[103.1, 121.5], distances=[0.8, 1.2])
            rain = dict(record, rain=True, flying=False, delivered=False, counts=[81] * 3, pairs=81, ready=81,
                        clock=42.5, duration=42.5)
            times = [42.17902483337, 42.18693708710]
            clock = dict(stage=2, dial=[292, 35, 116], book=1, running=False,
                         solved=True, rays=[True, True], arrivals=times, lag=times[0]-times[1])
            folded = dict(stage=2, mask=192, book=1, turn=True, unique=True, marked=True, groups=81,
                          sites=[[0, 0, 1, -1], [0, 0, 1, 1]],
                          time=[[0]*6+[112, 116], [0]*6+[89, 116]])
            star = dict(taps=0x8421, saved=True, count=4, span=[2, 2], error=0.1767766952966369,
                        chosen=54, choices=[6, 12, 54, 60, 66, 72, 78],
                        lights=[[1, 1, 0], [1, 0, 1], [1, 1, 1]] + [[1, 0, 0]]*4)
            tape = dict(round=2, cuts=0, anchor=-1, landed=False, bars=[0.97] + [0.03]*34)
            rift = dict(task=6, setting=[27, 70], rank=1, seals=1, alive=[True, True],
                        running=False, guide=False, gap=2.530759222181281,
                        angles=[0, -48.652626036927415, -114.40617064438325],
                        arrivals=[30, 29.536153005099848, 27.005393782918567],
                        t=29.536153005099848, duration=32.84080818743308, horizon=32.84080818743308,
                        times=[15.340808187433083, 17.2361972106135, 32.84080818743308, 29.536153005099848],
                        points=[[5.202923391572981, 5.26204681158924], [9.909339168554895, -11.260772497592864]])
            burn = dict(stamps=1, mission=2, t=.350635946398705, times=[.350635946398705, .720672417138366, 0, 0, 2.17882005323525, 0],
                        frame=True, running=False, parallel=True, pinned=[86,10], best=[86,5],
                        speed=86, angle=5, solved=False, rotating=[.4380759585384446], target=2.17882005323525)
            images = expose(2, 8, 1)
            pulses = [(i, t) for i, t in enumerate(burn["times"]) if t]
            events = sorted(([i, j, t+4*p[3]] for i, (_, t) in enumerate(pulses) for j, p in enumerate(images)), key=lambda u:u[2])
            now = events[4][2]
            camera = dict(task=5, source=[2,8,1], burn=[86,1], guest=[86,1], images=images, pulses=pulses,
                          events=events, t=now, duration=events[-1][2], table=False, album=1, focus=1, edges=384,
                          lit=[[i,j] for i,j,t in events if now-.12 <= t <= now], running=False, ready=False)
            camera["score"] = len(camera["lit"])
            envelope = dict(mail=True, guest=False, test=True, lost=3, source=[1,3,4,16,21,0],
                            count=5, steps=[21,9,8,22,1], kept=True, solved=False)
            spin = dict(test=4, arm=[1,2,4,16,21,0], steps=[1,15,6,8,10,0], reference=[18,-36,0,-36],
                        spin=[-18,36,0,36], power=[0,1], phase=0, marks=1, kept=[False, False, True, False])
            loop = dict(test=2, marks=1, met=False, kept=[False, False, True, False],
                        steps=[12, 14, 0, 1, 2, 0], raw=[-521, 521, -600, -400], error=15.76872569)
            dark = dict(stage=2, x=-2, z=4, mass=2, side=-1, aim=2, day=60, instrument=7, stars=1,
                        pixels=0, passive=0, mirrorPixels=43, signal=[5,2,1,990,990,947], state="Resolved")
            def mark(digit, n, other=None):
                return dict(code=digit*16, visible=digit*16, level=23, items=n,
                            pages=4, page=0, flip=False, tag="", omitted=False,
                            changes=n-1 if other else 0, peer=other*16 if other else None)
            report = dict(sentMark=mark("1",14), nativeIn=mark("1",14,"d"), nativeOut=mark("2",16),
                          previewMark=mark("2",16,"a"), returnedMark=mark("2",16),
                          web=world, drawing=dict(echo=True, slot=1), steps=[dict(name=n) for n in names],
                          sentArray=folded.copy(), returnedArray=folded.copy(),
                          sentLens=camera.copy(), returnedLens=camera.copy(),
                          sentRift=rift.copy(), returnedRift=rift.copy(),
                          sentBurn=burn.copy(), returnedBurn=burn.copy(),
                          sentMail=envelope.copy(), returnedMail=envelope.copy(),
                          sentSpin=spin.copy(), returnedSpin=spin.copy(),
                          sentLoop=loop.copy(), returnedLoop=loop.copy(),
                          sentBalance=dark.copy(), returnedBalance=dark.copy(),
                          sentStar=star.copy(), returnedStar=star.copy(),
                          sentTape=tape.copy(), returnedTape=tape.copy(),
                          sentClock=dict(clock, judged=True, clock=max(times)),
                          returnedClock=dict(clock, judged=False, clock=0),
                          webRain=dict(rain, done=0, marked=False), nativeRain=rain,
                          empty=dict(bows=0, rays=0, ears=0, tapes=0, duets=0, rings=-1, spins=-1, letter=-1, flights=-1, rifts=-1, lenses=-1, dark=-1, depth=-1, second=-1, bodies=0, drafts=0), shot=dict(record, delivered=True, clock=103.1, duration=103.1),
                          nativeAim=dict(record, delivered=False, clock=0),
                          nativeShot=dict(record, delivered=True, clock=103.1, duration=103.1),
                          returned=dict(record, delivered=False, clock=0))
            for key in ("imported", "exported", "preview", "reopened"):
                report[key] = dict(world, drafts=int(key != "imported"), bows=1, rays=1, ears=1, tapes=1, duets=1, rings=1, spins=1, letter=2, flights=1, rifts=1, lenses=1, dark=1, depth=48, second=54)
            path.write_text(json.dumps(report))
            self.assertIn(world["hash"], round_trip(root, root)[-1])
            for key, field, bad, reason in [
                ("sentMark", "level", 21, "星印显示"),
                ("nativeIn", "peer", None, "星印比较"),
                ("nativeOut", "items", 13, "星印显示"),
                ("previewMark", "tag", "DRF1", "星印显示"),
                ("returnedMark", "visible", "e"*16, "星印显示"),
                ("imported", "hash", "0000000000000000", "迁移后状态改变"),
                ("exported", "tick", 71, "迁移后状态改变"),
                ("preview", "drafts", 0, "未带回桌面创作的图纸"),
                ("reopened", "bodies", 2, "迁移后状态改变"),
                ("drawing", "echo", False, "未带回桌面创作的图纸"),
                ("empty", "bows", 1, "未在空白旅程"),
                ("empty", "tapes", 1, "逆潮书签"),
                ("imported", "duets", 0, "逆潮书签"),
                ("imported", "rifts", 0, "先到的我"),
                ("empty", "rifts", 1, "先到的我"),
                ("sentRift", "rank", 2, "先果凭证"),
                ("returnedRift", "t", 29.536, "先果凭证"),
                ("returnedRift", "alive", [False, True], "先果凭证"),
                ("preview", "lenses", -1, "一星五影"),
                ("empty", "lenses", 1, "一星五影"),
                ("sentLens", "focus", 2, "自由曝光"),
                ("returnedLens", "source", [1,5,8], "自由曝光"),
                ("preview", "flights", 0, "引力渡口"),
                ("empty", "flights", 1, "引力渡口"),
                ("sentBurn", "t", .3505, "两条发射"),
                ("returnedBurn", "pinned", [86, 5], "两条发射"),
                ("returnedBurn", "solved", True, "两条发射"),
                ("preview", "letter", 1, "断星记录"),
                ("empty", "letter", 0, "断星记录"),
                ("sentMail", "steps", [1,22,8,9,21], "断星原题"),
                ("returnedMail", "kept", False, "断星原题"),
                ("preview", "spins", 2, "干涉记录"),
                ("empty", "spins", 0, "干涉记录"),
                ("sentSpin", "arm", [], "旋量符号"),
                ("returnedSpin", "spin", [18,-36,0,-36], "旋量符号"),
                ("returnedSpin", "power", [1,0], "旋量符号"),
                ("exported", "rings", 0, "星盘回环"),
                ("empty", "rings", 1, "星盘回环"),
                ("sentLoop", "steps", [1, 2, 0, 12, 14, 0], "星盘换序"),
                ("returnedLoop", "raw", [-521, 521, -400, -600], "星盘换序"),
                ("returnedLoop", "met", True, "星盘换序"),
                ("exported", "dark", 0, "暗星天平"),
                ("empty", "dark", 1, "暗星天平"),
                ("sentBalance", "aim", 1, "暗星天平"),
                ("returnedBalance", "signal", [5, 2, 1, 947, 947, 990], "暗星天平"),
                ("empty", "depth", 48, "定星记录"),
                ("imported", "second", 48, "定星记录"),
                ("sentStar", "taps", 15, "补拍"),
                ("returnedStar", "lights", [[1, 1, 1]]*7, "补拍"),
                ("returnedStar", "chosen", 6, "补拍"),
                ("sentStar", "error", 0, "补拍"),
                ("sentTape", "round", 1, "逆潮回算"),
                ("returnedTape", "bars", [0]*35, "逆潮回算"),
                ("empty", "ears", 1, "听阵记录"),
                ("imported", "ears", 0, "听阵记录"),
                ("returnedArray", "mask", 1, "听阵回算"),
                ("returnedArray", "sites", folded["sites"][::-1], "听阵回算"),
                ("sentArray", "turn", False, "听阵回算"),
                ("sentArray", "time", [[0]*6+[92, 116]]*2, "听阵回算"),
                ("empty", "rays", 1, "归光钟记录"),
                ("exported", "rays", 0, "归光钟记录"),
                ("sentClock", "dial", [292, 35, 117], "归光钟回算"),
                ("sentClock", "judged", False, "归光钟回算"),
                ("sentClock", "lag", 0.25, "归光钟回算"),
                ("returnedClock", "arrivals", times[::-1], "归光钟回算"),
                ("returnedClock", "clock", max(times), "归光钟回算"),
                ("exported", "bows", 0, "未在空白旅程"),
                ("shot", "delivered", False, "发射记录不符"),
                ("nativeShot", "clock", 0, "发射记录不符"),
                ("nativeAim", "done", 2, "发射记录不符"),
                ("webRain", "done", 1, "星雨试射"),
                ("webRain", "delivered", True, "星雨试射"),
                ("nativeRain", "counts", [81, 81, 80], "星雨试射"),
                ("nativeRain", "ready", 80, "星雨试射"),
                ("nativeRain", "flying", True, "星雨试射"),
                ("nativeRain", "marked", False, "星雨试射"),
                ("nativeShot", "moments", [103.1, 121.500001], "发射终点不同"),
                ("shot", "distances", [], "发射终点不同"),
                ("returned", "aim", [21, 34], "发射记录不符"),
                ("returned", "clock", 1, "发射记录不符"),
                ("returned", "neighbours", [True, False, True, True], "发射记录不符"),
            ]:
                broken = dict(report)
                broken[key] = {**report[key], field: bad}
                path.write_text(json.dumps(broken))
                with self.subTest(key=key), self.assertRaisesRegex(ValueError, reason):
                    round_trip(root, root)
            path.write_text(json.dumps(dict(report, previewMark=mark("8",16,"d"))))
            with self.assertRaisesRegex(ValueError, "星印交接"):
                round_trip(root, root)
            # Agreement alone cannot certify two identical corrupt transfers.
            moved = dict(rift, points=[[5.2, 5.26], rift["points"][1]])
            path.write_text(json.dumps(dict(report, sentRift=moved, returnedRift=moved)))
            with self.assertRaisesRegex(ValueError, "Time gate: position"):
                round_trip(root, root)
            reaimed = dict(camera, images=[images[1], *images[1:]])
            path.write_text(json.dumps(dict(report, sentLens=reaimed, returnedLens=reaimed)))
            with self.assertRaisesRegex(ValueError, "Camera: images"):
                round_trip(root, root)
            shifted = dict(report, nativeRain=dict(rain, clock=42.500001, duration=42.500001))
            path.write_text(json.dumps(shifted))
            with self.assertRaisesRegex(ValueError, "星雨最后抵达时刻不同"):
                round_trip(root, root)
            report["steps"].pop()
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, "原生窗口操作不完整"):
                round_trip(root, root)


class AndroidPackageTests(unittest.TestCase):
    def test_each_distribution_carries_the_right_processor_build(self):
        ids = {"arm64-v8a": (2, 183), "armeabi-v7a": (1, 40), "x86_64": (2, 62)}

        def write(path, targets, wrong=False):
            prefix = "base/" if path.suffix == ".aab" else ""
            with ZipFile(path, "w") as z:
                for target in targets:
                    bits, machine = ids[target]
                    header = b"\x7fELF" + bytes([bits, 1]) + bytes(12) + bytes([0 if wrong else machine, 0])
                    z.writestr(f"{prefix}lib/{target}/libinfinity.so", header)

        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for mode in ["debug", "release-unsigned"]:
                for arch in [*ids, "universal"]:
                    write(root / f"app-{arch}-{mode}.apk", ids if arch == "universal" else [arch])
            bundle = root / "app-release-unsigned.aab"
            write(bundle, ids)
            packages = list(root.iterdir())
            android_packages(packages)
            for candidate in (packages[1:], packages + [bundle]):
                with self.assertRaises(ValueError):
                    android_packages(candidate)
            write(bundle, ["arm64-v8a"])
            with self.assertRaisesRegex(ValueError, "引擎库"):
                android_packages(packages)
            write(bundle, ids, wrong=True)
            with self.assertRaisesRegex(ValueError, "处理器"):
                android_packages(packages)


class AppleProfileTests(unittest.TestCase):
    def setUp(self):
        self.now = dt.datetime(2026, 1, 15)
        self.team = "TEST000001"
        self.meta = {
            "ApplicationIdentifierPrefix": [self.team],
            "TeamIdentifier": [self.team],
            "UUID": "11111111-2222-3333-4444-555555555555",
            "Platform": ["iOS"],
            "CreationDate": self.now - dt.timedelta(days=1),
            "ExpirationDate": self.now + dt.timedelta(days=1),
            "Entitlements": {
                "application-identifier": self.team + "." + BUNDLE,
                "com.apple.developer.team-identifier": self.team,
            },
            "DeveloperCertificates": [b"metadata fixture, no private key"],
        }
        self.cert = hashlib.sha1(self.meta["DeveloperCertificates"][0], usedforsecurity=False).hexdigest().upper()
        self.identities = f'  1) {self.cert} "fixture"\n'

    def check(self):
        return options(self.meta, self.identities, self.now)

    def test_local_export_only(self):
        _, uuid, chosen, opts = self.check()
        self.assertEqual(self.cert, chosen)
        self.assertEqual(opts["destination"], "export")
        self.assertEqual(opts["method"], "app-store-connect")
        self.assertEqual(opts["provisioningProfiles"], {BUNDLE: uuid})
        self.meta["ProvisionedDevices"] = ["one"]
        self.assertEqual(self.check()[3]["method"], "release-testing")
        self.meta["ProvisionsAllDevices"] = True
        self.assertEqual(self.check()[3]["method"], "enterprise")

    def test_expired_or_early_rejected(self):
        for change in (-1, 1):
            with self.assertRaises(ValueError):
                options(self.meta, self.identities, self.now + dt.timedelta(days=change * 2))

    def test_development_or_wrong_app_rejected(self):
        self.meta["Entitlements"]["get-task-allow"] = True
        with self.assertRaises(ValueError):
            self.check()
        self.meta["Entitlements"]["get-task-allow"] = False
        self.meta["Entitlements"]["application-identifier"] = self.team + ".other"
        with self.assertRaises(ValueError):
            self.check()

    def test_missing_certificate_rejected(self):
        self.identities = "0 valid identities found"
        with self.assertRaises(ValueError):
            self.check()

    def test_no_data_from_profile_is_a_path(self):
        self.meta["UUID"] = "../../other"
        with self.assertRaises(ValueError):
            self.check()


class EvidenceTests(unittest.TestCase):
    def test_versions_agree(self):
        self.assertRegex(version(), r"^\d+\.\d+\.\d+$")

    def test_files_hashed_in_sorted_order(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)
            (p / "z").write_bytes(b"z")
            (p / "a").write_bytes(b"world")
            files = hashes(p)
            self.assertEqual(list(files), ["a", "z"])
            self.assertEqual(files["a"], {"bytes": 5, "sha256": hashlib.sha256(b"world").hexdigest()})
            (p / "unexpected.p12").touch()
            with self.assertRaises(ValueError):
                hashes(p)

    def test_lens_recovery_is_bound_to_each_actual_adapter(self):
        import struct
        import zlib

        def chunk(name, data):
            return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

        # Inert container fixture. The live native readback and colour
        # threshold are exercised by pictures() in the native self-test.
        data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 960, 540, 8, 0, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes(961 * 540), 0)) + chunk(b"IEND", b""))
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            report = root / "report.md"
            record = ("| ✓ | 黑洞之宴 | 10.0 | 100 | 768 | `gl-0-5.png` |\n"
                      "✓ 透镜副本 4147200 → 0 → 2449408 字节（960×540 → 736×416），世界保持原状，重建后读回 815 种颜色，`gl-0-lens.png`。\n")
            report.write_text(record)
            (root / "gl-0-5.png").write_bytes(data)
            restored = root / "gl-0-lens.png"
            for corrupt in (None, data[:-1], data + b"x"):
                if corrupt is not None:
                    restored.write_bytes(corrupt)
                with self.assertRaises(ValueError):
                    lens_proof(report)
            restored.write_bytes(data)
            self.assertEqual(lens_proof(report), 1)
            for bad in (record * 2, record.replace("→ 0", "→ 1"), record.replace("815", "0"),
                        record.replace("4147200", "373"), record.replace("736×416", "736×400"), record.replace("gl-0-5", "gl-2-5"),
                        record.replace("gl-0-lens", "../gl-0-lens")):
                report.write_text(bad)
                with self.assertRaises(ValueError):
                    lens_proof(report)
            report.write_text(record)
            (root / "metal-0-5.png").write_bytes(data)
            with self.assertRaises(ValueError):
                lens_proof(report)
            (root / "metal-0-lens.png").write_bytes(data)
            report.write_text(record + record.replace("gl-0", "metal-0").replace("4147200", "2073600").replace("2449408", "1224704"))
            self.assertEqual(lens_proof(report), 2)

    def test_endurance_rejects_shortened_interrupted_or_stale_runs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            src = root / "endurance"
            src.mkdir()
            (src / "summary.md").write_text("fixture")
            run = {"state": "complete", "elapsed": 127000}
            sample = {"minute": 2.05, "frames": 144, "elapsed": 12000, "fps": 12,
                      "view": "黑洞之宴", "width": 192, "height": 256, "lensWidth": 192, "lensHeight": 256,
                      "lensBytes": 393216, "lensIdle": 0}
            report = {"schema": "infinity-lab/1", "build": "0.0.1 · aaaaabb", "quick": False,
                      "sessions": {"endurance": run}, "marks": [sample]}

            def check():
                (src / "report.json").write_text(json.dumps(report))
                return endurance(root, root, "0.0.1", "aaaaabbbbb")

            check()
            for obj, key, bad in [(report, "build", "0.0.1 · local"), (report, "quick", True),
                                  (run, "state", "stopped"), (run, "elapsed", 3500),
                                  (sample, "minute", 1.0), (sample, "fps", 45),
                                  (sample, "lensIdle", True), (sample, "lensIdle", 1),
                                  (sample, "lensWidth", 0), (sample, "lensHeight", 252),
                                  (sample, "lensHeight", False), (sample, "width", 193),
                                  (sample, "lensBytes", 0), (sample, "lensBytes", 393217),
                                  (sample, "lensBytes", 4096), (sample, "width", -10)]:
                old = obj[key]
                obj[key] = bad
                with self.assertRaises(ValueError):
                    check()
                obj[key] = old

    def test_web_release_checks_exact_engine_path_and_license(self):
        with tempfile.TemporaryDirectory() as d:
            site = Path(d)
            (site / "assets").mkdir()
            (site / "wasm").mkdir()
            (site / "wasm/audio.wasm").touch()
            module = site / "assets/infinity_bg-x_VL-3.zst"
            notice = site / "fzstd-LICENSE.txt"
            # These small fixtures exercise packaging only. Node and browsers check the whole module.
            module.write_bytes(bytes.fromhex("28 b5 2f fd"))
            with self.assertRaisesRegex(ValueError, "许可"):
                check_web_engine(site)
            notice.write_bytes(b"license")
            check_web_engine(site)
            for name in ["duplicate.zst", "assets/infinity_bg-extra.zst", "assets/engine.wasm"]:
                extra = site / name
                extra.touch()
                with self.assertRaises(ValueError):
                    check_web_engine(site)
                extra.unlink()
            wrong = module.rename(site / module.name)
            with self.assertRaisesRegex(ValueError, "分段主程序"):
                check_web_engine(site)
            wrong.rename(module)
            module.write_bytes(b"oops")
            with self.assertRaisesRegex(ValueError, "帧头"):
                check_web_engine(site)
            module.unlink()
            with self.assertRaisesRegex(ValueError, "分段主程序"):
                check_web_engine(site)

    def test_report_must_include_all_shards_and_cannot_hide_failures(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            out = root / "reports"
            out.mkdir()
            for name in ("index.html", "lab.html", "wiki.html", "sw.js", "manifest.webmanifest", "wasm/audio.wasm", "assets/infinity_bg-test.zst"):
                f = root / "web" / name
                f.parent.mkdir(parents=True, exist_ok=True)
                f.touch()
            (root / "web/assets/infinity_bg-test.zst").write_bytes(bytes.fromhex("28 b5 2f fd"))
            (root / "web/fzstd-LICENSE.txt").write_bytes(b"license")
            plans = root / "plans"
            plans.mkdir()
            catalog = {"chromium": [], "webkit": []}
            # Read the producer's matrix, not a second copy of the old counts.
            # The workflow uses inline entries and a global job-index across both engines.
            workflow = (Path(__file__).resolve().parents[1] / ".github/workflows/ci.yml").read_text()
            job = workflow.split("\n  browser:\n", 1)[1].split("\n    steps:", 1)[0]
            matrix = re.findall(r"^\s*-\s*\{\s*browser:\s*(\w+),", job, re.M)
            self.assertIn('name: "browser-${{ matrix.browser }}-${{ strategy.job-index }}"', workflow)
            self.assertTrue(matrix)
            for i, browser in enumerate(matrix):
                with self.assertRaises(ValueError):
                    web(root, out)
                folder = root / f"browser-{browser}-{i}"
                folder.mkdir()
                stats = dict(unexpected=0, expected=1, skipped=2, flaky=0)
                suite = {"title": "group", "specs": [{
                    "title": "touch", "line": i, "column": 3, "file": "play.spec.ts",
                    "tests": [{"projectName": q} for q in ("phone", "tablet", "desktop")]}]}
                catalog[browser].append(suite)
                data = {"stats": stats, "suites": [suite]}
                (folder / "report.json").write_text(json.dumps(data))
                (folder / "report.xml").write_text("<testsuites/>")
            for browser, suites in catalog.items():
                (plans / (browser + ".json")).write_text(json.dumps({"suites": suites}))
            self.assertIn(folder.name, "".join(web(root, out)))
            for index, engine in enumerate(matrix):
                shard = root / f"browser-{engine}-{index}"
                hidden = root / "removed"
                shard.rename(hidden)
                with self.assertRaisesRegex(ValueError, "分片不匹配"):
                    web(root, out)
                hidden.rename(shard)
            wrong = root / f"browser-chromium-{i}"
            folder.rename(wrong)
            with self.assertRaisesRegex(ValueError, "分片不匹配"):
                web(root, out)
            wrong.rename(folder)
            for name in ("report.json", "report.xml"):
                good = folder / name
                body = good.read_bytes()
                good.unlink()
                with self.assertRaisesRegex(ValueError, "缺少浏览器报告"):
                    web(root, out)
                good.touch()
                with self.assertRaisesRegex(ValueError, "缺少浏览器报告"):
                    web(root, out)
                good.write_bytes(body)
            extra = root / "browser-extra"
            extra.mkdir()
            with self.assertRaisesRegex(ValueError, "分片不匹配"):
                web(root, out)
            extra.rmdir()
            for q in ("phone", "unlisted"):
                suite["specs"][0]["tests"][1]["projectName"] = q
                (folder / "report.json").write_text(json.dumps(data))
                with self.assertRaisesRegex(ValueError, "遗漏或重复"):
                    web(root, out)
            suite["specs"][0]["tests"][1]["projectName"] = "tablet"
            stats["skipped"] = 1
            (folder / "report.json").write_text(json.dumps(data))
            with self.assertRaisesRegex(ValueError, "测试数不匹配"):
                web(root, out)
            stats["skipped"] = 2
            stats["unexpected"] = 1
            (folder / "report.json").write_text(json.dumps(data))
            with self.assertRaises(ValueError):
                web(root, out)
