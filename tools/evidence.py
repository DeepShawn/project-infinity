#!/usr/bin/env python3
"""Collect actual build and test outputs from one Actions run. No network or credentials."""
import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib
from zipfile import ZipFile

if __package__:
    from .restart_check import check as confirm_restarts
    from .paper_check import verify as confirm_paper
    from .postmark_check import verify as postmarks
    from .trials import device, golden
    from .ios_check import confirm_ios, screen as capture_size
    from .window_check import confirm
    from .android_pair import confirm as pair_check, sha as apk_sha
    from .tide_check import complete as confirm_tide
    from .sky_check import complete as confirm_sky
    from .ray_check import complete as confirm_ray
    from .acoustic_check import complete as confirm_ears
    from .undertow_check import complete as confirm_tape
    from .meridian_check import complete as confirm_stars
    from .dark_check import complete as confirm_dark
    from .narrows_check import complete as confirm_narrows
    from .returning_check import complete as confirm_returning, inspect_rift
    from .guide_check import complete as confirm_guide
    from .parallax_check import complete as confirm_parallax
    from .library_check import complete as confirm_library
    from .field_check import complete as confirm_field
    from .fix_check import complete as confirm_fix
    from .freight_check import complete as confirm_freight
    from .hand_check import complete as confirm_stamp
    from .rates_check import complete as confirm_rates
    from .wings_check import complete as confirm_wings
    from .dayfall_check import complete as confirm_dayfall
    from .stream_check import complete as confirm_stream
    from .inkwalk_check import complete as confirm_inkwalk
    from .airmail_check import complete as confirm_airmail
    from .wind_check import complete as confirm_wind
    from .lesson_check import complete as confirm_lesson
    from .room_guide_check import complete as confirm_room_guide
    from .twins_check import complete as confirm_twins
    from .righting_check import complete as confirm_righting
    from .caustic_check import complete as confirm_camera, inspect_plate
    from .detour_check import complete as confirm_detour
    from .spin_check import complete as confirm_spin
    from .armillary_check import complete as confirm_ring
    from .document_check import complete as confirm_inbox, validate_bridges
else:
    from restart_check import check as confirm_restarts
    from paper_check import verify as confirm_paper
    from postmark_check import verify as postmarks
    from trials import device, golden
    from ios_check import confirm_ios, screen as capture_size
    from window_check import confirm
    from android_pair import confirm as pair_check, sha as apk_sha
    from tide_check import complete as confirm_tide
    from sky_check import complete as confirm_sky
    from ray_check import complete as confirm_ray
    from acoustic_check import complete as confirm_ears
    from undertow_check import complete as confirm_tape
    from meridian_check import complete as confirm_stars
    from dark_check import complete as confirm_dark
    from narrows_check import complete as confirm_narrows
    from returning_check import complete as confirm_returning, inspect_rift
    from guide_check import complete as confirm_guide
    from parallax_check import complete as confirm_parallax
    from library_check import complete as confirm_library
    from field_check import complete as confirm_field
    from fix_check import complete as confirm_fix
    from freight_check import complete as confirm_freight
    from hand_check import complete as confirm_stamp
    from rates_check import complete as confirm_rates
    from wings_check import complete as confirm_wings
    from dayfall_check import complete as confirm_dayfall
    from stream_check import complete as confirm_stream
    from inkwalk_check import complete as confirm_inkwalk
    from airmail_check import complete as confirm_airmail
    from wind_check import complete as confirm_wind
    from lesson_check import complete as confirm_lesson
    from room_guide_check import complete as confirm_room_guide
    from twins_check import complete as confirm_twins
    from righting_check import complete as confirm_righting
    from caustic_check import complete as confirm_camera, inspect_plate
    from detour_check import complete as confirm_detour
    from spin_check import complete as confirm_spin
    from armillary_check import complete as confirm_ring
    from document_check import complete as confirm_inbox, validate_bridges

ROOT = Path(__file__).resolve().parent.parent


def require(ok, why):
    if not ok:
        raise ValueError(why)


def version(root=ROOT):
    v = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    web = root / "platforms/web"
    for p in [web / "package.json", web / "package-lock.json"]:
        require(json.loads(p.read_text())["version"] == v, f"{p.name} 版本不一致")
    ios = (root / "platforms/ios/project.yml").read_text()
    require(f'INFINITY_VERSION: "{v}"' in ios, "Xcode 版本不一致")
    require(f"## {v}" in (root / "CHANGELOG.md").read_text(), "缺少当前版本的变更记录")
    return v


def hashes(folder):
    result = {}
    for p in sorted(folder.rglob("*")):
        require(not p.is_symlink(), f"不允许链接 {p}")
        if not p.is_file():
            continue
        key = p.relative_to(folder).as_posix()
        require(not any(c in key for c in "\r\n\\"), "不安全的文件名")
        require(p.suffix.lower() not in (".p12", ".keystore", ".mobileprovision", ".jks", ".key", ".pem"), "构建目录含签名材料")
        with p.open("rb") as f:
            result[key] = {"bytes": p.stat().st_size, "sha256": hashlib.file_digest(f, "sha256").hexdigest()}
    require(result, "空的构建目录")
    return result


def cases(report):
    """Do not key on spec.id. Playwright merges projects and uses the
    first project's opaque ID, which can change in a filtered invocation."""
    require(not report.get("errors"), "Playwright 报告列出未处理错误")
    def walk(suite, path):
        for spec in suite.get("specs", []):
            for test in spec["tests"]:
                yield (test["projectName"], spec["file"], spec["line"], spec["column"], *path, spec["title"])
        for child in suite.get("suites", []):
            yield from walk(child, (*path, child["title"]))
    return Counter(walk(report, ()))


def check_plan(folder, browser, actual):
    plan = folder / "plans" / (browser + ".json")
    require(plan.is_file(), f"缺少 {browser} 未分片清单")
    expected = cases(json.loads(plan.read_text()))
    require(bool(expected) and all(n == 1 for n in expected.values()), "空白或重复的测试清单")
    require(expected == actual, f"{browser} 遗漏或重复测试。缺少 {list((expected-actual))[:2]}，额外 {list((actual-expected))[:2]}")
    return len(expected)


def check_web_engine(site):
    """Ensure the tested Pages artifact still contains one engine and its decoder license."""
    packed = [p.relative_to(site).as_posix() for p in site.rglob("*.zst") if p.is_file()]
    require(len(packed) == 1 and re.fullmatch(r"assets/infinity_bg-[A-Za-z0-9_-]+\.zst", packed[0]),
            "需要一份分段主程序")
    # The Node build already decodes every frame and compares the resulting bytes to Rust's output.
    with (site / packed[0]).open("rb") as stream:
        require(stream.read(4) == bytes.fromhex("28 b5 2f fd"), "主程序缺少 Zstandard 帧头")
    wasm = {p.relative_to(site).as_posix() for p in site.rglob("*.wasm") if p.is_file()}
    require(wasm == {"wasm/audio.wasm"}, "独立 Wasm 文件只应包含音频工作线程")
    license_file = site / "fzstd-LICENSE.txt"
    require(license_file.is_file() and license_file.stat().st_size > 0, "缺少 fzstd 许可")


def web(folder, out):
    for name in ["index.html", "lab.html", "wiki.html", "sw.js", "manifest.webmanifest", "wasm/audio.wasm"]:
        require((folder / "web" / name).is_file(), "缺少 " + name)
    check_web_engine(folder / "web")
    # Keep an independent release contract. The packaging test exercises it
    # with the actual workflow's browser names and global strategy.job-index.
    # 7 phone + 2 landscape + 4 tablet + 3 desktop + 2 GPU + 2 expedition.
    required = {f"browser-chromium-{i}" for i in range(20)} | {"browser-webkit-20", "browser-webkit-21"}
    tasks = {p.name for p in folder.glob("browser-*")}
    require(tasks == required, f"浏览器分片不匹配 {sorted(tasks ^ required)}")
    reports = [folder / name / "report.json" for name in sorted(required)]
    for report in reports:
        for f in (report, report.with_suffix(".xml")):
            require(f.is_file() and f.stat().st_size, f"缺少浏览器报告 {f}")
    entries = {"chromium": Counter(), "webkit": Counter()}
    rows = ["| 浏览器任务 | 首次通过 | 重试后通过 | 跳过 | 失败 |", "|---|---:|---:|---:|---:|"]
    for p in reports:
        report = json.loads(p.read_text())
        stats = report["stats"]
        require(stats["unexpected"] == 0 and stats["expected"] + stats["flaky"] > 0, f"{p} 有失败或未运行")
        part = cases(report)
        require(part.total() == sum(stats[k] for k in ["expected","flaky","skipped"]), f"{p} 测试数不匹配")
        entries[p.parent.name.split("-")[1]].update(part)
        tag = p.parent.name
        rows.append(f"| {tag} | {stats['expected']} | {stats['flaky']} | {stats['skipped']} | {stats['unexpected']} |")
        shutil.copyfile(p.with_suffix(".xml"), out / (tag + ".xml"))
    for name, covered in entries.items():
        count = check_plan(folder, name, covered)
        rows += ["", f"{name} 的 {count} 个条目和未分片清单逐项匹配，含显式跳过的项目。"]
    rows += ["", "移动端数据来自浏览器模拟。重试与跳过项请查阅对应的 JUnit XML 和浏览器原始报告。", "",
             "静态文件的完整性和首屏体积由构建任务检查。Pages 地址与部署结果见独立的发布任务。"]
    return rows


def endurance(folder, out, version, sha):
    src = folder / "endurance" / "report.json"
    data = json.loads(src.read_text())
    require(data["schema"] == "infinity-lab/1" and data["build"] == f"{version} · {sha[:7]}", "耐久测试版本不匹配")
    run = data["sessions"]["endurance"]
    require(run["state"] == "complete" and data["quick"] is False and run["elapsed"] >= 120000, "没有完成两分钟实测")
    marks = data["marks"]
    require(marks and marks[-1]["minute"] >= 2, "记录过短")
    for item in marks:
        require(item["frames"] >= 2 and item["elapsed"] >= 11995, "采样时间或帧数不足")
        size, idle = item.get("lensBytes"), item.get("lensIdle")
        require(type(size) is int and 0 <= size <= 8 * 16384**2 and size % 4 == 0
                and type(idle) is int and 0 <= idle < 120 and (size > 0 or idle == 0),
                "透镜副本统计不完整")
        x, y = item.get("lensWidth"), item.get("lensHeight")
        require(all(type(k) is int and 0 <= k <= 16384 for k in (x, y))
                and ((size == x == y == 0) or (size > 0 and size in (x * y * 4, x * y * 8))),
                "透镜副本尺寸与字节数不符")
        if item.get("view") == "黑洞之宴":
            w, h = item.get("width"), item.get("height")
            require(type(w) is int and w > 0 and type(h) is int and h > 0 and x >= w and y >= h and idle == 0,
                    "黑洞画面没有活跃的透镜副本")
        actual = 1000 * item["frames"] / item["elapsed"]
        require(abs(actual - item["fps"]) < 1e-6, "帧率与原始样本不符")
    shutil.copyfile(src, out / "endurance.json")
    shutil.copyfile(src.with_name("summary.md"), out / "endurance.md")
    return ["", f"另附 {len(marks)} 份连续观测样本，前台运行 {run['elapsed']/1000:.1f} 秒。软件渲染视口的结果见 endurance.md 和 endurance.json。"]


def visibility(folder, out, version, sha):
    """Verify tab lifecycle again from the downloaded foreground report."""
    src = folder / "endurance" / "tabs" / "visibility.json"
    data = json.loads(src.read_bytes())
    require(data["schema"] == "infinity-visibility/1" and data["build"] == f"{version} · {sha[:7]}"
            and data["errors"] == [], "后台实测版本不匹配或浏览器出错")
    taps = data.get("touches", [])
    require([t["name"] for t in taps] == ["set", "rates", "pace-toggle", "back", "back", "set", "rates"],
            "帧率记录触摸路径不完整")
    last = 0
    for tap in taps:
        events = tap["events"]
        require([e["type"] for e in events] == ["pointerdown", "pointerup"]
                and all(e["trusted"] is True and e["kind"] == "touch"
                        and type(e["id"]) is int and e["id"] == events[0]["id"]
                        and all(type(e[k]) in (int, float) and math.isfinite(e[k]) and e[k] > 0
                                for k in ("seen", "stamp")) for e in events), "触摸边缘不是同一根手指")
        down, up = events
        require(last < down["stamp"] and 0 < up["stamp"]-down["stamp"] < 600
                and down["seen"] <= up["seen"], "点按时间或先后次序不符")
        last = up["stamp"]
    hide, show = data["changes"]
    start, away, end = (data[k] for k in ("start", "away", "end"))
    before, left = data["first"]
    right, after = data["second"]
    sequence = [start, before, left, hide, away, show, right, after, end]
    require(hide["trusted"] is True and show["trusted"] is True
            and [s["state"] for s in sequence] == ["visible"]*3 + ["hidden"]*2 + ["visible"]*4,
            "浏览器未报告完整的前后台切换")
    require(all(type(s["submitted"]) is int and s["submitted"] >= 0 and type(s["when"]) in (float, int)
                and s["when"] >= 0 and math.isfinite(s["when"]) for s in sequence)
            and all(a["when"] <= b["when"] and a["submitted"] <= b["submitted"]
                    for a, b in zip(sequence, sequence[1:])), "切页采样次序有误")
    gap = show["when"]-hide["when"]
    require(gap >= 7400 and hide["submitted"] == away["submitted"] == show["submitted"], "后台收到新帧或离开过短")
    for a, b in ((before, left), (right, after)):
        require(b["submitted"]-a["submitted"] >= 6 and b["when"]-a["when"] >= 1800, "前台提交不足")
    r = data["record"]
    require(r["active"] is True and r["bad"] is False and r["scene"] == "home" and r["backend"] == "Gl"
            and all(type(r[k]) is int for k in ("seconds", "pictures", "peak"))
            and 3000 <= 1000*r["seconds"] <= end["when"]-start["when"]-gap
            and 0 < r["peak"] < 1000*gap and 0 < r["pictures"] <= end["submitted"]-start["submitted"],
            "前台记录与实际提交或离开间隔不符")
    shutil.copyfile(src, out / "visibility.json")
    return ["", f"切到 Wiki {gap/1000:.2f} 秒。前后台交界的提交计数均为 {hide['submitted']}，"
            f"前台共记录 {r['seconds']} 个整秒。详见 visibility.json。"]


def listening(folder, out, version, sha):
    # Check from scratch after downloading the artifacts. Bind the recorded
    # results to the worklet shipped in this exact static site.
    capture = folder / "endurance" / "sonar"
    proof = json.loads(subprocess.check_output(
        [sys.executable, "-B", ROOT / "benchmarks/listening.py", capture]))
    require(proof["build"] == f"{version} · {sha[:7]}", "听阵录音版本不一致")
    digest = hashlib.sha256((folder / "web/wasm/audio.wasm").read_bytes()).hexdigest()
    require(proof["worklet"] == digest, "听阵录音使用了不同的声音模块")
    (out / "listening.json").write_text(json.dumps(proof, ensure_ascii=False, indent=2) + "\n")
    return ["", "叩门及听阵在浏览器断网重载后记录了 16 次敲击。复查了四段 WAV 的左右起音、"
            "峰值与转门前后的对照。逆潮七次试听由两耳记录复算。"
            f"逐项比较 {proof['coast']['words']:,} 个采样，最大偏差 {max(proof['coast']['errors'].values())} 个量化单位。"
            "记录和文件见 listening.json 与 web-endurance 的 sonar 目录。"]


def star_report(d):
    for key, count, compared in (("sentMark", 14, False), ("nativeIn", 14, True),
                                 ("nativeOut", 16, False), ("previewMark", 16, True),
                                 ("returnedMark", 16, False)):
        s = d.get(key)
        require(isinstance(s, dict) and s.get("level") == 23 and s.get("items") == count
                and s.get("pages") == 4 and s.get("page") == 0 and s.get("tag") == ""
                and s.get("flip") is False and s.get("code") == s.get("visible")
                and re.fullmatch("[0-9a-f]{16}", str(s.get("code", ""))), "星印显示异常 " + key)
        if compared:
            require(re.fullmatch("[0-9a-f]{16}", str(s.get("peer", "")))
                    and s["code"] != s["peer"] and 1 <= s["changes"] <= count, "星印比较异常 " + key)
        else:
            require(s["peer"] is None and s["changes"] == 0, "星印误用本地进度 " + key)
    require(d["sentMark"]["code"] == d["nativeIn"]["code"]
            and d["returnedMark"] == d["nativeOut"]
            and d["previewMark"]["code"] == d["nativeOut"]["code"] != d["sentMark"]["code"],
            "星印交接不一致")


def star_files(folder, out):
    report = json.loads((out / "round-trip.json").read_bytes())
    played = json.loads((out / "reexport.json").read_bytes())["played"]
    src, = (folder / "travel").rglob("round-trip.json")
    a, b = postmarks(src.parent, report, played)
    return ["", f"独立解压三个行囊文件，五处读数都对应文件内容。"
            f"从网页寄出时星印为 `{a}`。原生窗口增加一张图纸和页号后为 `{b}`，"
            "在空白设备预览并重寄后保持一致。"]


def round_trip(folder, out):
    reports = list((folder / "travel").rglob("round-trip.json"))
    require(len(reports) == 1, "缺少双向迁移记录")
    d = json.loads(reports[0].read_text())
    snapshot = d["web"]
    require(snapshot["bodies"] == 3 and snapshot["tick"] > 12 and snapshot["lever"] == 0
            and re.fullmatch("[0-9a-f]{16}", snapshot["hash"]), "无暂停存档")
    for stage in ["imported", "exported", "preview", "reopened"]:
        require(all(d[stage][k] == snapshot[k] for k in ("hash", "bodies", "tick")), f"迁移后状态改变 {stage}")
    require([d[k]["drafts"] for k in ("imported", "exported", "preview")] == [0, 1, 1]
            and d["drawing"]["echo"] is True and d["drawing"]["slot"] == 1, "未带回桌面创作的图纸")
    require(all(d[k].get("bows") == 1 for k in ("imported", "exported", "preview"))
            and all(d.get("empty", {}).get(k) == 0 for k in ("bows", "bodies", "drafts")),
            "未在空白旅程读回发射记录")
    require(all(d[k].get("rays") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("rays") == 0, "归光钟记录未随行囊往返")
    require(all(d[k].get("ears") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("ears") == 0, "听阵记录未随行囊往返")
    for key in ("tapes","duets"):
        require(all(d[k].get(key)==1 for k in ("imported","exported","preview")) and d["empty"].get(key)==0,
                "逆潮书签未随行囊往返")
    require(all((d[k].get("depth"), d[k].get("second")) == (48, 54) for k in ("imported", "exported", "preview"))
            and (d["empty"].get("depth"), d["empty"].get("second")) == (-1, -1), "定星记录未随行囊往返")
    require(all(d[k].get("dark")==1 for k in ("imported","exported","preview"))
            and d["empty"].get("dark")==-1, "暗星天平记录未随行囊往返")
    require(all(d[k].get("rings") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("rings") == -1, "星盘回环未随行囊往返")
    require(all(d[k].get("spins") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("spins") == -1, "干涉记录未随行囊往返")
    require(all(d[k].get("letter") == 2 for k in ("imported", "exported", "preview"))
            and d["empty"].get("letter") == -1, "断星记录未随行囊往返")
    require(all(d[k].get("rifts") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("rifts") == -1, "先到的我未随行囊往返")
    rift = d.get("sentRift")
    require(isinstance(rift, dict) and rift == d.get("returnedRift")
            and rift["seals"] == 1 and rift["task"] == 6 and rift["setting"] == [27, 70]
            and rift["rank"] == 1 and rift["t"] == rift["times"][3] < rift["times"][2]
            and rift["alive"] == [True, True] and not rift["running"] and not rift["guide"],
            "先果凭证或两球同台时刻发生变化")
    inspect_rift(rift)
    require(all(d[k].get("flights") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("flights") == -1, "引力渡口未随行囊往返")
    flight = d["sentBurn"]
    require(flight == d["returnedBurn"] and flight["stamps"] == 1 and flight["mission"] == 2
            and flight["t"] == flight["times"][0] and flight["frame"] and not flight["running"]
            and flight["parallel"] and flight["pinned"] == [86, 10] and flight["best"] == [86, 5]
            and flight["speed"] == 86 and flight["angle"] == 5 and not flight["solved"]
            and abs(flight["rotating"][0] - .4380759585384446) < 1e-9
            and abs(flight["target"] - 2.17882) < 5e-6, "两条发射或回看时刻发生变化")
    require(all(d[k].get("lenses") == 1 for k in ("imported", "exported", "preview"))
            and d["empty"].get("lenses") == -1, "一星五影未随行囊往返")
    camera = d.get("sentLens")
    require(isinstance(camera, dict) and camera == d.get("returnedLens")
            and camera["task"] == 5 and camera["source"] == [2, 8, 1] and camera["album"] == 1
            and camera["burn"] == camera["guest"] == [86, 1] and not camera["table"]
            and camera["focus"] == 1 and camera["t"] == camera["events"][4][2]
            and all(t == flight["times"][int(i)] for i, t in camera["pulses"]),
            "自由曝光或渡口灯号改变")
    inspect_plate(camera)
    envelope = d.get("sentMail")
    require(isinstance(envelope, dict) and envelope == d.get("returnedMail")
            and all(envelope.get(k) == v for k,v in dict(
                mail=True, guest=False, test=True, lost=3, source=[1,3,4,16,21,0],
                count=5, steps=[21,9,8,22,1], kept=True, solved=False).items()),
            "断星原题、在途路线或已完成的回信丢失")
    pair = d.get("sentSpin")
    require(isinstance(pair, dict) and pair == d.get("returnedSpin")
            and all(pair.get(k) == v for k,v in dict(
                test=4, arm=[1,2,4,16,21,0], steps=[1,15,6,8,10,0],
                reference=[18,-36,0,-36], spin=[-18,36,0,36], power=[0,1], phase=0,
                marks=1, kept=[False, False, True, False]).items()),
            "旋量符号、参照臂或光强改变")
    loop = d.get("sentLoop")
    require(isinstance(loop, dict) and loop == d.get("returnedLoop")
            and loop.get("met") is False and loop.get("test") == 2 and loop.get("marks") == 1
            and loop.get("kept") == [False, False, True, False]
            and loop.get("steps") == [12, 14, 0, 1, 2, 0] and loop.get("raw") == [-521, 521, -600, -400]
            and loop.get("error") == 15.76872569, "星盘换序后指针或凭证改变")
    observation = d.get("sentBalance")
    require(isinstance(observation, dict) and observation == d.get("returnedBalance")
            and all(observation.get(k)==v for k,v in dict(
                stage=2, x=-2, z=4, mass=2, side=-1, aim=2, day=60, instrument=7, stars=1,
                pixels=0, passive=0, mirrorPixels=43, signal=[5,2,1,990,990,947], state="Resolved").items()),
            "暗星天平的干预或底片改变")
    # Seed 8, stations 4 and 5. The ship sees seven ranges. Each of the
    # two outer stations has one additional alignment with the ship.
    plate = d.get("sentStar")
    require(isinstance(plate, dict) and plate == d.get("returnedStar") and plate.get("taps") == 0x8421
            and plate.get("saved") is True and plate.get("count") == 4 and plate.get("span") == [2, 2]
            and type(plate.get("error")) in (float, int) and abs(plate["error"] - math.sqrt(2)/8) < 1e-12
            and plate.get("chosen") == 54 and plate.get("choices") == [6, 12, 54, 60, 66, 72, 78]
            and plate.get("lights") == [[1, 1, 0], [1, 0, 1], [1, 1, 1]] + [[1, 0, 0]]*4,
            "补拍的误差、镜位或第二颗星不符")
    tape=d.get("sentTape",{})
    levels=tape.get("bars",[])
    require(tape==d.get("returnedTape") and tape.get("round")==2 and tape.get("anchor")==-1
            and tape.get("landed") is False and tape.get("cuts")==0 and len(levels)==35
            and all(type(v) in (float,int) and math.isfinite(v) and -1<=v<=1 for v in levels)
            and max(levels)>.70 and max(levels)>min(levels), "逆潮回算未复现下一声")
    for key in ("sentArray", "returnedArray"):
        q = d.get(key, {})
        require(q.get("stage") == 2 and q.get("turn") is True and q.get("mask") == 192
                and q.get("book") == 1 and q.get("unique") is True and q.get("marked") is True
                and q.get("groups") == 81 and q.get("sites") == [[0, 0, 1, -1], [0, 0, 1, 1]]
                and q.get("time") == [[0]*6+[112, 116], [0]*6+[89, 116]], f"听阵回算失配 {key}")
    # The independent radial quadrature in benchmarks/clock.py gives these
    # station times at r=5, including a 29-tick wait for the second pulse.
    times = [42.17902483337, 42.18693708710]
    for label in ("sentClock", "returnedClock"):
        q = d.get(label, {})
        judged = label == "sentClock"
        require(q.get("stage") == 2 and q.get("dial") == [292, 35, 116] and q.get("book") == 1
                and q.get("running") is False and q.get("judged") is judged
                and q.get("solved") is True and q.get("rays") == [True, True]
                and len(q.get("arrivals", [])) == 2
                and all(abs(x-y) < 1e-7 for x, y in zip(q["arrivals"], times))
                and abs(q.get("lag", math.inf) - (times[0]-times[1])) < 1e-7
                and q.get("clock") == (max(q["arrivals"]) if judged else 0),
                f"归光钟回算不符 {label}")
    for stage in ("shot", "nativeAim", "nativeShot", "returned"):
        fired = stage in ("shot", "nativeShot")
        s = d.get(stage, {})
        require(s.get("room") == 2 and s.get("done") == 1 and s.get("aim") == [21, 35]
                and s.get("neighbours") == [True] * 4 and s.get("mask") == 3
                and s.get("marked") is True and s.get("solved") is True
                and s.get("delivered") is fired
                and (s.get("clock") == s.get("duration") and s.get("duration", 0) > 0
                     if fired else s.get("clock") == 0), f"迁移前后发射记录不符 {stage}")
    for stage, marked in [("webRain", False), ("nativeRain", True)]:
        s = d.get(stage, {})
        require(s.get("room") == 2 and s.get("aim") == [21, 35]
                and s.get("rain") is True and s.get("flying") is False and s.get("delivered") is False
                and s.get("marked") is marked and s.get("done") == int(marked)
                and s.get("pairs") == s.get("ready") == 81 and s.get("counts") == [81] * 3
                and s.get("clock") == s.get("duration") and 0 < s.get("duration", 0) <= 180,
                f"星雨试射不完整或改写了进度 {stage}")
    require(abs(d["webRain"]["duration"] - d["nativeRain"]["duration"]) <= 1e-7,
            "星雨最后抵达时刻不同")
    a, b = d["shot"], d["nativeShot"]
    require(a.get("ends") == b.get("ends") == [11, 1]
            and all(len(a.get(k, [])) == len(b.get(k, [])) == 2
                    and all(math.isfinite(x) and math.isfinite(y) and abs(x - y) <= 1e-7
                            for x, y in zip(a[k], b[k])) for k in ("moments", "distances")),
            "网页与原生发射终点不同")
    star_report(d)
    require([s["name"] for s in d["steps"]] == [
        "incoming-stars", "incoming-stars-back", "preview", "imported", "course", "range", "third", "rain", "landed", "exit", "sky",
        "world", "home", "draft", "echo", "post", "inbox", "outgoing-stars", "outgoing-stars-back", "export"
    ], "原生窗口操作不完整")
    shutil.copyfile(reports[0], out / "round-trip.json")
    return ["", "## 网页与原生文件往返", "",
            f"网页和 Linux 的 81 对试射均双中，最后一支在第 {d['nativeRain']['duration']:.6f} 步抵达。试射前后均保留原有进度。"
            f"三体世界在第 {snapshot['tick']} 拍暂停。手机视口导出、Linux 窗口读入、按原速度再次发射、新建回声图纸并导出。"
            f"空白手机视口用带回的归光钟刻度 (292, 35, 116) 重算两束光的抵达时刻，读数从零开始。"
            "折声阵带回两只斜向听筒和出口方向，两处镜像的第一声分别在 28 与 22.25 毫秒抵达。"
            "星盘保留了一份通关凭证，当前路线仍按相反顺序绕两圈，针尖相差 15.77°。"
            f"先果的记录仍在。另一组双门在第 {rift['t']:.6f} 秒停表，蓝球先到，金球尚未入门。"
            "双星间的两次发射保留五度之差。携带一条返航凭证，回看仍停在首次过 L1 的瞬间。"
            "断星来信仍停在第 5 步，调回六步绕路后金灯恢复全亮。"
            "一星五影带回同船底片和另一处自由曝光。渡口三次发光与双星镜的十五次到达逐一复算。"
            "干涉仪带回两条六步航线，旋量互为相反数，零相移时金灯熄灭、蓝灯全亮。"
            "暗星天平仍在第四维。沿 W 推第三颗亮星后，模型和镜像在第 60 天分别为 990 和 947 像素。"
            "第七星的 16 天文单位及补拍的 14.63 天文单位保留，七档三镜的 21 个判断一致。"
            "逆潮在第二声重新计算 35 座塔的混合相关，离开和返回网页的读数逐项一致。"
            f"同一视口还复核第三关初速 (21, 35) 与四邻判定，世界摘要均为 `{snapshot['hash']}`。详见 [状态记录](round-trip.json)。"]


def reexport(folder, out):
    # journey_check has re-encoded the first file, setting only the advancing
    # play clock. Bind its comparison to the two downloaded containers.
    reports = list((folder / "travel").rglob("reexport.json"))
    require(len(reports) == 1, "缺少行囊重打包记录")
    path = reports[0]
    root = path.parent
    require((root / "round-trip.json").is_file(), "重打包不属于本次往返")
    proof = json.loads(path.read_bytes())
    version, count = proof.get("pass"), proof.get("chunks")
    require(type(version) is int and 15 <= version <= 65535 and type(count) is int and 9 <= count <= 256,
            "重打包版本或块数不符")
    pair = proof.get("played")
    require(isinstance(pair, list) and len(pair) == 2
            and all(type(t) in (float, int) and math.isfinite(t) for t in pair)
            and 0 <= pair[0] <= pair[1] <= 3.2e10, "重打包游玩时长异常")
    for key, f in (("before", root / "native/infinity-journey.infinity"), ("after", root / "reexport.infinity")):
        require(f.is_file() and 9 < f.stat().st_size <= 24 << 20, "缺少重打包文件")
        with f.open("rb") as stream:
            require(stream.read(5) == "∞P".encode() + b"\x01", "重打包容器头错误")
            stream.seek(0)
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        require(proof.get(key) == {"sha256": digest, "bytes": f.stat().st_size}, f"重打包文件摘要不匹配 {key}")
    shutil.copyfile(path, out / "reexport.json")
    return ["", f"将 Linux 窗口导出的第 {version} 版行囊带回网页并直接导出。"
            f"只同步游玩时长后重新编码全部 {count} 个块，整份文件逐字节一致。"
            "两份文件的摘要与时长记录见 [reexport.json](reexport.json)。"]


def relay_trip(folder, out):
    reports = list((folder / "travel").rglob("relay-trip.json"))
    require(len(reports) == 1, "缺少跨设备接力记录")
    data = json.loads(reports[0].read_text())
    web, native, hand, changed, back = (data[k] for k in ("web", "verified", "take", "edited", "reopened"))
    require(web["paused"] and web["lives"] == 2 and web["tick"] > 0
            and re.fullmatch("[0-9a-f]{16}", web["hash"]), "缺少暂停的平行时间线")
    require(native["verified"] and hand["paused"] and hand["guest"]
            and all(web[k] == native[k] == hand[k] for k in ("tick", "lives", "hash")), "原生重演或接手偏离")
    dist = math.dist([hand[k] for k in "xyzw"], [changed[k] for k in "xyzw"])
    require(math.isfinite(dist) and dist > 0.1 and math.isclose(dist, data["distance"])
            and changed["paused"] and changed["guest"] and changed["tick"] > web["tick"]
            and changed["hash"] != web["hash"], "原生接手后没有真实位移")
    require(back["turns"] == back["forks"] == 1 and back["verified"] and back["lives"] == 2
            and all(back[k] == changed[k] for k in ("tick", "lives", "hash")), "返回网页的接力偏离")
    steps = data["steps"]
    require([s["name"] for s in steps] == ["start", "checked", "handoff", "walk", "changed", "send"],
            "接力操作不完整")
    for s in steps:
        path = reports[0].parent / "native" / (s["name"] + ".png")
        require(path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == s["sha256"],
                "接力窗口截图不匹配 " + s["name"])
    shutil.copyfile(reports[0], out / "relay-trip.json")
    return ["", "## 两台设备走一条平行线", "",
            f"手机视口在第 {web['tick']} 拍交接，Linux 重演至同一时刻，接手后移动 {dist:.2f} 米。"
            f"网页复读第 {back['tick']} 拍，摘要为 `{back['hash']}`。详见 [接力记录](relay-trip.json)。"]


ANDROID_TARGETS = {"arm64-v8a": (2, 183), "armeabi-v7a": (1, 40), "x86_64": (2, 62)}


def mail_trip(data, target):
    a, b, station, past, other = (data[k] for k in ("mail", "webMail", "station", "history", "webPast"))
    require(not station["finished"] and not station["received"] and not station["success"]
            and station["task"] == 3 and station["hash"] == target
            and (station["gate"], station["turn"]) == (120, 1), "收信站未继承跨端航路")
    for mail in (a, b):
        require(mail["task"] == 3 and mail["finished"] and not mail["playing"]
                and mail["passed"] == 0 and not mail["success"]
                and mail["sent"] == [145, 195, 245]
                and len(mail["arrivals"]) == 3 and len(mail["images"]) > 0
                and all(t > s for t, s in zip(mail["arrivals"], mail["sent"]))
                and sorted(range(3), key=mail["arrivals"].__getitem__) == mail["received"]
                and abs(mail["focus"] - sum(mail["arrivals"])/3) < 1e-7
                and all(120 <= t < mail["focus"] for t in mail["images"]), "光邮自选的接收顺序或曝光时刻不符")
    require(a["received"] == b["received"] and len(a["images"]) == len(b["images"])
            and all(abs(x-y) < 1e-7 for key in ("arrivals", "images")
                    for x, y in zip(a[key], b[key])), "跨端光路偏差")
    # Free charts have a seed-dependent number of mean-focus images. Instead
    # of picking a fixed image number, visit the actual second emission.
    chosen, picked = data["chosen"], data["picked"]
    for q in (chosen, picked):
        k = q["selected"]
        require(q["finished"] and q["received"] == a["received"]
                and abs(q["focus"] - a["arrivals"][1]) < 1e-7
                and 0 <= k < len(q["images"]) and abs(q["images"][k] - 195) < 1e-7,
                "未能找到第二封信的发信时刻")
    require(chosen["selected"] == picked["selected"] == past["selected"]
            and past["time"] == 195 and past["tick"] == other["tick"] == 198
            and past["hash"] == other["hash"] and past["hash"] != target
            and re.fullmatch("[0-9a-f]{16}", past["hash"])
            and other["dim"] == 4 and other["lines"] == 2 and other["active"] == 1
            and other["lever"] == 0, "光邮进入的历史不符")
    order = "、".join("甲乙丙"[i] for i in a["received"])
    return (f"两端各从航图发三封信，均按{order}的顺序收到。在收信时刻的平均值观测到 {len(a['images'])} 个像。"
            f"选乙信进入第 195 拍的沙盒时，摘要均为 `{past['hash']}`。")


def ferry_trip(folder, out):
    reports = list((folder / "travel").rglob("ferry-trip.json"))
    require(len(reports) == 1, "缺少渡星原生航行记录")
    root = reports[0].parent
    data = json.loads(reports[0].read_text())
    web, start, middle, plan, flight, back = (data[k] for k in ("web", "original", "middle", "forecast",
                                                              "arrived", "reopened"))
    target = web["hash"]
    require(web["flying"] and web["mode"] == "author" and not web["success"] and web["course"] == 2
            and web["time"] == 270 and web["line"] == 1 and web["gate"] == 120 and web["turn"] == 1
            and re.fullmatch("[0-9a-f]{16}", target), "作者未完成四维试飞")
    require(start["target"] == target and start["mode"] == "letter" and start["ratio"] > 1
            and start["index"] == 3 and middle["index"] == 15 and middle["turn"] == 0
            and not middle["flying"], "没有从不同的初始条件开始调节")
    require(not plan["flying"] and not plan["success"] and plan["ratio"] == 0 and plan["hash"] == target,
            "预报有偏差或提前通关")
    require(flight["success"] and flight["flying"] and flight["paused"] and flight["passed"] == 0
            and all(flight[k] == web[k] for k in ("tick", "time", "line", "gate", "turn", "w", "vw", "hash")),
            "原生飞行没有按计划相会")
    require(back["lines"] == 2 and back["active"] == 1 and back["twin"] == 0 and back["dim"] == 4
            and back["bodies"] == 3 and back["lever"] == 0 and back["hash"] == target
            and back["tick"] == web["tick"], "重新导入的沙盒缺少历史或状态不符")
    files = (root / "ferry.infinity", root / "native" / "infinity-orbits.infinity")
    sizes = data["sizes"]
    require([f.stat().st_size for f in files] == [sizes["card"], sizes["world"]]
            and 0 < sizes["card"] <= 128 < sizes["world"], "航图与完整世界的文件长度不符")
    require([hashlib.sha256(f.read_bytes()).hexdigest() for f in files]
            == [data["sha256"][k] for k in ("card", "world")], "航图或沙盒文件内容发生变化")
    mail = mail_trip(data, target)
    names = ["open", "axis", "plus", "launch", "rendezvous", "station", "received", "choose",
             "past", "resume", "both", "orbits", "laws", "export"]
    require([s["name"] for s in data["steps"]] == names, "原生调节过程不完整")
    for s in data["steps"]:
        path = root / "native" / (s["name"] + ".png")
        require(path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == s["sha256"],
                "渡星截图不符 " + s["name"])
    shutil.copyfile(reports[0], out / "ferry-trip.json")
    for f in files:
        shutil.copyfile(f, out / f.name)
    return ["", "## 一张航图，两个宇宙", "",
            f"网页试飞的[航图](ferry.infinity)为 {sizes['card']} 字节。Linux 原生窗口调节时刻与 W 方向并飞到终点。"
            f"{mail}"
            f"导回的[沙盒](infinity-orbits.infinity)为 {sizes['world']} 字节，保留两条历史，当前摘要为 `{target}`。"
            "详见[航行记录](ferry-trip.json)。"]


def imprint_trip(folder, out):
    reports = list((folder / "travel").rglob("imprint-trip.json"))
    require(len(reports) == 1, "缺少四维拓印的来回记录")
    root = reports[0].parent
    data = json.loads(reports[0].read_text())
    record = data["record"]
    web = data["web"]
    poses = [[0, 0, 0], [15, 0, 0], [30, 0, 0], [30, -15, 0], [30, -15, 15]]
    require(web["degrees"] == poses[-1] and web["mode"] == "design"
            and web["stone"] == "正十六胞体", "出题步骤不符")
    require(len(record["history"]) == len(data["replay"]) == len(poses), "缺少逐次试印")
    for pose, native_step, browser_step in zip(poses, record["history"], data["replay"]):
        for step in [native_step, browser_step]:
            require(step["mode"] == "guest" and step["degrees"] == pose and step["count"] == 0
                    and step["stone"] == web["stone"] and step["view"] == "Desk"
                    and step["exact"] == (pose == poses[-1]), "解题过程不符")
            require(len(step["gaps"]) == 3 and all(math.isfinite(x) and x >= 0 for x in step["gaps"])
                    and len(step["faces"]) == 3 and min(step["faces"]) >= 4, "三层截面记录不全")
        require(native_step["faces"] == browser_step["faces"]
                and all(abs(a-b) < 1e-9 for a, b in zip(native_step["gaps"], browser_step["gaps"])),
                "两端测得不同的截面")
    require(record["won"]["view"] == "Success" and record["export"]["view"] == "Export"
            and record["won"]["exact"] and record["export"]["exact"]
            and record["won"]["faces"] == web["faces"] == data["solved"]["faces"]
            and data["solved"] == data["replay"][-1], "没有收印或转寄")
    card = root / "impressions.infinity"
    posted = card.read_bytes()
    require(len(posted) == 97 and b"CAST" in posted and b"TURN" not in posted
            and posted == (root / "native" / card.name).read_bytes()
            and hashlib.sha256(posted).hexdigest() == data["sha256"], "转寄后原题改变")
    names = [f"turn-{i}" for i in range(4)] + ["check", "forward", "save"]
    require([s["name"] for s in record["steps"]] == names, "原生窗口逐次操作不全")
    for s in record["steps"]:
        shot = root / "native" / (s["name"] + ".png")
        require(hashlib.sha256(shot.read_bytes()).hexdigest() == s["sha256"], "拓印截图不符 " + s["name"])
    shutil.copyfile(reports[0], out / "imprint-trip.json")
    shutil.copyfile(card, out / card.name)
    return ["", "## 四维拓印", "",
            "浏览器留下[三层印模](impressions.infinity)，原生窗口逐轴转动。"
            "解开后转寄的 97 字节与原题一致。回到手机视口，重做四步，"
            "各层面数相同，越界差值小于十亿分之一。详见[逐步读数](imprint-trip.json)。"]


def letter_trip(folder, out):
    """Confirm both downloaded letters, the native solution and the restored draft."""
    import base64
    if __package__:
        from .detour_check import SOURCE, LIGHT, TARGET, check_flight
    else:
        from detour_check import SOURCE, LIGHT, TARGET, check_flight
    reports = list((folder / "travel").rglob("letter-trip.json"))
    require(len(reports) == 1, "缺少或重复的断星回信")
    root = reports[0].parent
    native = root / "linux"
    d = json.loads(reports[0].read_bytes())
    a, b = d["author"], d["verified"]
    require(a == d["restored"] and a["source"] == a["steps"] == SOURCE and a["lost"] == 3
            and a["spin"] == TARGET and a["select"] and not any(a[k] for k in ("guest","kept","test")),
            "断星草稿在来信后发生变化")
    record = json.loads((native / "native-letter.json").read_bytes())
    require(d["record"] == record and len(record["readings"]) == 7, "缺少原生绕路记录")
    check_flight(b, LIGHT, "web", guest=True)
    require(b["received"] and b["raw"] == a["raw"], "带回的信没有对齐罗盘")
    for i, s in enumerate(record["readings"]):
        check_flight(s, LIGHT[:i], f"native {i}", guest=True)
        require(not s["received"] and not s["hint"] and s["kept"] is (i == 6), "原生窗口读到了答案")
    controls = [f"port:{k}" for k in LIGHT] + ["post-send", "post-file"]
    names = [f"hop-{i}" for i in range(7)] + ["reply"]
    require([(s["name"],s["screen"],s["control"]) for s in record["steps"]] ==
            [(k,"armillary",c) for k,c in zip(names,controls)], "断星操作路径错误")
    for step in record["steps"]:
        raw = (native / (step["name"]+".png")).read_bytes()
        require(hashlib.sha256(raw).hexdigest() == step["sha256"]
                and capture_size(raw) == (step["width"],step["height"]), "断星画面不符")
    require(d["code"] != d["reply"], "回信与题目相同")
    for path,key,digest in [(root / "detour.infinity","code","sha256"),
                            (native / "detour-reply.infinity","reply","replySha256")]:
        raw = path.read_bytes()
        require(0 < len(raw) <= 64 and b"MISS" in raw and hashlib.sha256(raw).hexdigest() == d[digest]
                and base64.urlsafe_b64encode(raw).decode().rstrip("=") == d[key], "断星文件损坏")
    shutil.copyfile(reports[0], out / "letter-trip.json")
    return ["", "## 断星来信", "",
            "手机视口画六步闭环，熄灭 04 号星。Linux 读取原题，用独立矩阵复算选路，在窗口逐站绕行。"
            "网页验算回信，三轴重合、金灯全亮，原题仍在。详见[往返记录](letter-trip.json)。"]


def reef_trip(folder, out):
    """The native guest gets only the chart. Check it against the direct solver."""
    import base64
    import csv
    reports = list((folder / "travel").rglob("reef-trip.json"))
    require(len(reports) == 1, "缺少绘海往返记录")
    root = reports[0].parent
    data = json.loads(reports[0].read_text())
    native = root / "native"
    record = json.loads((native / "native-reef.json").read_text())
    require(data["record"] == record, "网页与原生记录不一致")
    with (ROOT / "tests/reef.csv").open() as f:
        ref = next(row for row in csv.DictReader(f) if row["chart"] == "infinity")
    sites = [int(ref[k]) for k in ("dark", "bright")]
    expected = int(ref["degrees"]) // 15
    table = [list(map(int, ref[k].split())) for k in ("dark_readings", "bright_readings")]

    def check(q, phase, guest, reply):
        require(q["guest"] == guest and q["reply"] == reply and q["phase"] == phase
                and q["panel"] == "water" and not q["painting"] and not q["solving"]
                and q["rocks"] == len(ref["tiles"].split()) and q["sites"] == sites
                and q["readings"] == [row[phase] for row in table]
                and q["correct"] == (phase == expected), f"绘海复测不一致，档位 {phase}")

    check(data["author"], 0, False, False)
    check(data["verified"], expected, True, True)
    check(data["restored"], 0, False, False)
    require(len(record["readings"]) == expected + 1, "缺少逐档调相记录")
    for i, reading in enumerate(record["readings"]):
        check(reading, i, True, False)
    names = [f"phase-{i}" for i in range(expected + 1)] + ["reply"]
    require([s["name"] for s in record["steps"]] == names, "绘海原生窗口操作不完整")
    for step in record["steps"]:
        shot = native / (step["name"] + ".png")
        require(hashlib.sha256(shot.read_bytes()).hexdigest() == step["sha256"], "绘海截图不符")
    card, answer = root / "wave-map.infinity", native / "wave-answer.infinity"
    require(card.read_bytes() != answer.read_bytes()
            and base64.urlsafe_b64encode(card.read_bytes()).decode().rstrip("=") == data["code"],
            "海图和回信错误")
    for paper, key in [(card, "sha256"), (answer, "replySha256")]:
        raw = paper.read_bytes()
        require(0 < len(raw) <= 64 and b"REEF" in raw and hashlib.sha256(raw).hexdigest() == data[key],
                "绘海文件不符")
        shutil.copyfile(paper, out / paper.name)
    shutil.copyfile(reports[0], out / "reef-trip.json")
    return ["", "## 绘海", "",
            f"触控视口一笔画出 ∞，导出 [{card.stat().st_size} 字节海图](wave-map.infinity)。"
            "Linux 窗口逐档调相，按两座塔的实测强度判定并[回信](wave-answer.infinity)。"
            "网页重开核对正确相位和原稿，读数与独立积分一致。详见[往返记录](reef-trip.json)。"]


def loom_trip(folder, out):
    import base64
    reports = list((folder / "travel").rglob("loom-trip.json"))
    require(len(reports) == 1, "缺少三重廊原生求解记录")
    root = reports[0].parent
    data = json.loads(reports[0].read_text())
    record = data["record"]
    expected = 5 + (7 + 10 / 2 + 5 / 4) * 8 / 7
    for desk in [data["tested"], data["returned"], record["desk"], record["result"]]:
        require(desk["lengths"] == [5, 7, 10] and abs(desk["goal"] - expected) <= 0.000005, "题面不一致")
    require(data["tested"]["tested"] and not data["tested"]["guest"], "出题人未试走")
    require(record["result"]["guest"] and record["result"]["tested"], "原生窗口未完成解题")
    for incoming in (data["returned"], record["desk"]):
        require(incoming["guest"] and not incoming["tested"] and "wire" not in incoming
                and "solutions" not in incoming, "题笺带入了接线或通关记录")
    for start in (data["start"], record["start"]):
        require(start["links"] == [1, 0, 3, 2, 5, 4] and start["horizon"] == 15
                and not start["stamped"] and not start["met"], "未从独立的三座长廊开始")
    require([r["selected"] for r in record["readings"]] == [0, -1, 2, -1, 4, -1], "缺少逐对接线")
    solved = record["readings"][-1]
    require(not solved["stamped"] and not data["web"]["stamped"] and record["marked"]["stamped"],
            "留印前后的顺序不符")
    for loop in (data["web"], solved, record["marked"]):
        require(loop["links"] == [3, 4, 5, 0, 1, 2] and loop["path"] == [0, 2, 4, 0]
                and loop["met"] and loop["period"] == 3 and loop["ratio"] == 8
                and len(loop["parts"]) == 4
                and all(abs(a-b) < 1e-8 for a, b in zip(loop["parts"], [5, 7, 5, 1.25]))
                and abs(loop["horizon"] - expected) < 1e-8, "原生与网页须复现相同的光路")
    card = root / "three-halls.infinity"
    posted = card.read_bytes()
    require(0 < len(posted) <= 64 and posted == (root / "native" / card.name).read_bytes()
            and b"WEFT" in posted and b"WARP" not in posted
            and hashlib.sha256(posted).hexdigest() == data["sha256"]
            and base64.urlsafe_b64encode(posted).decode().rstrip("=") == data["code"], "题面在传递中改变")
    names = ["card", "enter"] + [f"gate-{i}" for i in (0, 3, 2, 5, 4, 1)]
    names += ["loop", "mark", "walk", "solved", "back", "copy"]
    require([s["name"] for s in record["steps"]] == names, "原生窗口操作不全")
    for s in record["steps"]:
        shot = root / "native" / (s["name"] + ".png")
        require(hashlib.sha256(shot.read_bytes()).hexdigest() == s["sha256"], "工坊截图不符 " + s["name"])
    shutil.copyfile(reports[0], out / "loom-trip.json")
    shutil.copyfile(card, out / card.name)
    return ["", "## 三座长廊，共用一个尽头", "",
            f"[题笺](three-halls.infinity)共 {len(posted)} 字节。三条长廊为 10、14、20 米，"
            f"两端测到的尽头都是 {expected:.6f} 米。原生窗口逐对接线、留印、步行再导出。"
            "网页重开时仍从三条独立闭路开始。详见[测量记录](loom-trip.json)。"]


def installations(folder, apks, out):
    debug, = [apk for apk in apks if apk.name.endswith("-x86_64-debug.apk")]
    product = None
    for proof in ("proof-android", "proof-android-26"):
        pair = json.loads((folder / proof / "pair.json").read_bytes())
        current = pair_check(pair)
        require(pair["product"]["sha256"] == apk_sha(debug), "模拟器装入了其他 APK")
        with ZipFile(debug) as apk:
            library = hashlib.sha256(apk.read("lib/x86_64/libinfinity.so")).hexdigest()
        require(pair["product"]["library"] == library, "模拟器引擎库不符")
        require(json.loads((folder / proof / "window.json").read_bytes())["package"] == current,
                "模拟器窗口与本次安装的应用不一致")
        same = (pair["local"], pair["product"])
        require(product is None or product == same, "两台模拟器没有使用同一对安装包")
        product = same
        shutil.copyfile(folder / proof / "pair.json", out / (proof.removeprefix("proof-") + "-pair.json"))
    return current


def android_packages(paths):
    """Check packaged machine code, including the AAB delivered to stores."""
    expected = {(mode, abi) for mode in ("debug", "release") for abi in (*ANDROID_TARGETS, "universal")}
    expected.add(("bundle", "universal"))
    for path in paths:
        if path.suffix == ".aab":
            mode, abi, prefix = "bundle", "universal", "base/"
        else:
            name = re.fullmatch(r"app-(.+)-(debug|release)(?:-unsigned)?\.apk", path.name)
            require(name, f"未知 APK 名称 {path.name}")
            abi, mode = name.groups()
            prefix = ""
        require((mode, abi) in expected, f"重复或多余的 Android 架构 {path.name}")
        expected.remove((mode, abi))
        targets = ANDROID_TARGETS if abi == "universal" else [abi]
        libraries = {f"{prefix}lib/{t}/libinfinity.so": t for t in targets}
        with ZipFile(path) as z:
            names = [n for n in z.namelist() if n.endswith("/libinfinity.so")]
            require(sorted(names) == sorted(libraries), f"引擎库不匹配 {path.name}")
            for n, target in libraries.items():
                with z.open(n) as lib:
                    head = lib.read(20)
                bits, machine = ANDROID_TARGETS[target]
                require(len(head) == 20 and head[:4] == b"\x7fELF" and head[4:6] == bytes((bits, 1))
                        and int.from_bytes(head[18:20], "little") == machine,
                        f"引擎与处理器不匹配 {path.name} {target}")
    require(not expected, f"缺少 Android 包 {sorted(expected)}")


def lens_proof(report):
    """Check the memory-pressure observation for every rendered adapter."""
    lines = report.read_text().splitlines()
    # The six public views are numbered. A notebook frame and a pressure
    # readback follow, with the same backend and adapter index.
    adapter = r"(?:metal|gl|vulkan|dx12)-[0-9]+"
    files = {p.name for p in report.parent.glob("*.png")}
    groups = {m[1] for f in files if (m := re.fullmatch(fr"({adapter})-(?:[0-9]+|studio|lens)\.png", f))}
    require(groups, "缺少图形后端记录")
    seen = set()
    header = re.compile(fr"✓ 透镜副本 ([0-9]+) → 0 → ([0-9]+) 字节（([0-9]+)×([0-9]+) → ([0-9]+)×([0-9]+)），世界保持原状，重建后读回 ([0-9]+) 种颜色，`({adapter})-lens\.png`。")
    for line in lines:
        if not line.startswith("✓ 透镜副本"):
            continue
        entry = header.fullmatch(line)
        require(entry, "透镜副本回收记录格式错误")
        before, after, x, y, w, h, colours = map(int, entry.groups()[:7])
        key = entry[8]
        require(key in groups and key not in seen, "重复或未知的图形后端 " + key)
        require(60 < colours <= 32768 and 0 < after <= before and 0 < w <= x <= 960 and 0 < h <= y <= 540
                and any((x * y * bpp, w * h * bpp) == (before, after) for bpp in (4, 8)),
                "透镜贴图大小或颜色数量异常 " + key)
        seen.add(key)
        require(any(r.startswith("| ✓ | 黑洞之宴 |") and r.endswith(f"| `{key}-5.png` |") for r in lines),
                "缺少同一后端的黑洞画面记录 " + key)
        for shot in ("5", "lens"):
            image = report.parent / f"{key}-{shot}.png"
            require(image.name in files and capture_size(image.read_bytes()) == (960, 540),
                    "透镜回收前后的原生画面不完整 " + key)
    require(seen == groups, "透镜回收遗漏图形后端")
    return len(seen)


def native(folder, out):
    reference = golden()
    release, revision = version(), os.environ["GITHUB_SHA"]
    paths = [p for p in folder.rglob("*") if p.is_file()]
    rows = ["| 目标 | 原生自检 |", "|---|---|"]
    for target in ["windows-x64", "macos-arm64", "linux-x64", "android", "ios"]:
        proof = folder / ("proof-" + target)
        reports = list(proof.rglob("report.md"))
        require(len(reports) == 1, "需要完整自检报告 " + target)
        report = reports[0]
        count = device(report.read_text(), target, release, revision, reference)
        adapters = lens_proof(report)
        if target == "ios":
            check = confirm_ios(proof)
            require(json.loads((proof / "window.json").read_text()) == check, "iOS 窗口记录不符")
            shutil.copyfile(proof / "window.json", out / "ios-window.json")
        if target == "linux-x64":
            confirm_tide(proof / "tide")
            shutil.copyfile(proof / "tide/voyage.json", out / "native-tide.json")
            bridges = proof / "document-bridges.txt"
            heap_limit = validate_bridges(bridges.read_text())
            shutil.copyfile(bridges, out / "document-bridges.txt")
            confirm_inbox(proof / "documents")
            shutil.copyfile(proof / "documents/documents.json", out / "native-documents.json")
            confirm_dark(proof / "dark")
            shutil.copyfile(proof / "dark/balance.json", out / "native-dark.json")
            confirm_righting(proof / "righting")
            shutil.copyfile(proof / "righting/righting.json", out / "native-righting.json")
            confirm_twins(proof / "twins")
            shutil.copyfile(proof / "twins/twins.json", out / "native-twins.json")
            confirm_inkwalk(proof / "inkwalk")
            shutil.copyfile(proof / "inkwalk/inkwalk.json", out / "native-inkwalk.json")
            confirm_airmail(proof / "airmail")
            shutil.copyfile(proof / "airmail/airmail.json", out / "native-airmail.json")
            confirm_wind(proof / "wind")
            shutil.copyfile(proof / "wind/wind.json", out / "native-wind.json")
            confirm_stream(proof / "stream")
            shutil.copyfile(proof / "stream/stream.json", out / "native-stream.json")
            confirm_dayfall(proof / "dayfall")
            shutil.copyfile(proof / "dayfall/dayfall.json", out / "native-dayfall.json")
            confirm_wings(proof / "wings")
            shutil.copyfile(proof / "wings/flutter.json", out / "native-flutter.json")
            confirm_rates(proof / "rates")
            shutil.copyfile(proof / "rates/rates.json", out / "native-rates.json")
            confirm_stamp(proof / "hand")
            shutil.copyfile(proof / "hand/seal.json", out / "native-seal.json")
            confirm_freight(proof / "freight")
            shutil.copyfile(proof / "freight/foldway.json", out / "native-foldway.json")
            confirm_fix(proof / "fix")
            shutil.copyfile(proof / "fix/fix.json", out / "native-fix.json")
            confirm_field(proof / "field")
            shutil.copyfile(proof / "field/field.json", out / "native-field.json")
            confirm_library(proof / "library")
            shutil.copyfile(proof / "library/library.json", out / "native-library.json")
            confirm_parallax(proof / "parallax")
            shutil.copyfile(proof / "parallax/parallax.json", out / "native-parallax.json")
            confirm_lesson(proof / "lesson")
            shutil.copyfile(proof / "lesson/lesson.json", out / "native-lesson.json")
            confirm_room_guide(proof / "room-guide")
            shutil.copyfile(proof / "room-guide/room-guide.json", out / "native-room-guide.json")
            confirm_guide(proof / "guide")
            shutil.copyfile(proof / "guide/guide.json", out / "native-guide.json")
            confirm_camera(proof / "caustic")
            shutil.copyfile(proof / "caustic/caustic.json", out / "native-caustic.json")
            confirm_returning(proof / "returning")
            shutil.copyfile(proof / "returning/returning.json", out / "native-returning.json")
            confirm_narrows(proof / "narrows")
            shutil.copyfile(proof / "narrows/narrows.json", out / "native-narrows.json")
            confirm_detour(proof / "detour")
            shutil.copyfile(proof / "detour/detour.json", out / "native-detour.json")
            confirm_spin(proof / "spin")
            shutil.copyfile(proof / "spin/spin.json", out / "native-spin.json")
            confirm_ring(proof / "armillary")
            shutil.copyfile(proof / "armillary/compass.json", out / "native-ring.json")
            confirm_stars(proof / "meridian")
            shutil.copyfile(proof / "meridian/stars.json", out / "native-stars.json")
            confirm_tape(proof / "undertow")
            shutil.copyfile(proof / "undertow/undertow.json", out / "native-undertow.json")
            confirm_ears(proof / "ears")
            shutil.copyfile(proof / "ears/ears.json", out / "native-ears.json")
            shutil.copyfile(proof / "ears/sonar.json", out / "native-sonar.json")
            confirm_ray(proof / "ray")
            shutil.copyfile(proof / "ray/optics.json", out / "native-ray.json")
            confirm_sky(proof / "sky")
            shutil.copyfile(proof / "sky/observed.json", out / "native-sky.json")
        if target in ("android", "linux-x64"):
            ui = proof if target == "android" else proof / "touch"
            confirm(ui, target == "android")
            shutil.copyfile(ui / "window.json", out / f"{target}-window.json")
        if target not in ("android", "ios"):
            binary = folder / ("infinity-" + target) / ("infinity.exe" if target == "windows-x64" else "infinity")
            require(binary.is_file() and binary.stat().st_size, "缺少可执行文件 " + target)
        label = target + (" 模拟器" if target in ("android", "ios") else "")
        rows.append(f"| {label} | [{count} 项实验与本次提交一致，{adapters} 个图形适配器重建透镜]({target}.md) |")
        shutil.copyfile(report, out / (target + ".md"))
    require((folder / "infinity-windows-x64-debug/infinity.exe").is_file(), "缺少 Windows Debug")
    compat = folder / "proof-android-26"
    confirm(compat, True, api26=True)
    restarts = folder / "proof-linux-x64" / "restarts"
    require(confirm_restarts(restarts) == json.loads((restarts / "restarts.json").read_bytes()),
            "启动恢复记录不一致")
    shutil.copyfile(restarts / "restarts.json", out / "restarts.json")
    paper = {}
    for key in ("linux-x64", "windows-x64", "macos-arm64", "android-26", "ios"):
        paper[key] = confirm_paper(folder / ("proof-" + key) / "paper", key)
    (out / "paper.json").write_text(json.dumps(paper, ensure_ascii=False, indent=2) + "\n")
    shutil.copyfile(compat / "window.json", out / "android-26-window.json")
    apks = [p for p in paths if p.suffix == ".apk"]
    aabs = [p for p in paths if p.suffix == ".aab"]
    android_packages(apks + aabs)
    instance = installations(folder, apks, out)
    unsigned = ["unsigned" in p.name for p in apks + aabs if "debug" not in p.name]
    require(len(set(unsigned)) == 1, "Android 签名状态不一致")
    rows += ["", "- [原生软件画面](paper.json)记录桌面、iOS 模拟器及 Android API 26 模拟器的实际呈现尺寸。Linux 与 Android 另由系统输入翻阅手册、取火、收集。",
             "- [Linux 启动恢复](restarts.json)分别测试快速退出、异常中断、自动切换与显式重试。"]
    rows += ["", "- Android 模拟器和 Linux 虚拟显示器均用系统输入完成取火、收集与转屏。Android 另验前后台恢复。",
             "- Linux X11 窗口通过按住和移动鼠标测量临界角两侧的轨迹。松开后时间、选择、视距及世界摘要不变。",
             "- Linux X11 分别用系统输入沿 W 方向推第三颗亮星、绕星盘飞两圈。换序后指针相差 15.77°，撤回并调回后与原指向一致。",
             "- Linux X11 使用可控的外部选取器延迟第一封来信，关闭重开后接收第二封。校样的两项复算结果均为 21。",
             f"- Linux 桌面 JVM 用 {heap_limit:,} 字节堆验证 JNI 读取及取消，128 MiB 输入只取前 67,108,865 字节。"
             "另由 C 调用 iOS 所用的 Rust 入口。未测试系统文件提供方、授权、弹窗或真实手机内存。",
             "- Android 8.0 最低版本的独立窗口测试还检查了系统版本、触控取火、后台切换和同进程返回。转屏和离屏自检在 API 34 测量。",
             f"- Android 8 和 14 模拟器先安装本地测试包，再安装 `{instance}`。签名不同，两个应用的 UID 分离，旧目录的标记文件仍在，新目录没有该标记。切换版本需手动导入行囊。",
             "- 已核对 8 个 APK 与 1 个 AAB 内的引擎库及 ELF 目标架构。涵盖 ARM64、ARMv7 和 x86_64。",
             "- Android Release " + ("待签名" if unsigned[0] else "已验签")]
    ios = [p for p in paths if p.suffix == ".ipa" or p.name.endswith(".xcarchive.zip")]
    require(len(ios) == 1, "需要一个 iOS 归档或 IPA")
    sealed = ios[0].suffix == ".ipa"
    with ZipFile(ios[0]) as z:
        launch = "Payload/" if sealed else "Infinity.xcarchive/Products/Applications/"
        require(launch + "Infinity.app/Infinity" in z.namelist(), "缺失 iOS 引擎")
    rows += ["- iOS " + ("已验签并导出 " + ios[0].name if sealed else "归档待签名，不能直接安装"), "",
             "Android 和 iOS 的结果来自模拟器。画面、基准和日志见相同运行编号下的 proof 制品。"]
    return rows


def collect(kind, folder, out):
    v = version()
    out.mkdir(parents=True, exist_ok=True)
    sha = os.environ["GITHUB_SHA"]
    require(re.fullmatch("[a-f0-9]{40}", sha), "提交标识无效")
    url = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{int(os.environ['GITHUB_RUN_ID'])}"
    summary = ["# 掌中无限 " + v, "", f"提交 `{sha}` · [构建与测试记录]({url})", ""]
    summary += (web if kind == "web" else native)(folder, out)
    if kind == "web":
        summary += endurance(folder, out, v, sha)
        summary += visibility(folder, out, v, sha)
        summary += listening(folder, out, v, sha)
        summary += round_trip(folder, out)
        summary += reexport(folder, out)
        summary += star_files(folder, out)
        summary += relay_trip(folder, out)
        summary += ferry_trip(folder, out)
        summary += loom_trip(folder, out)
        summary += imprint_trip(folder, out)
        summary += reef_trip(folder, out)
        summary += letter_trip(folder, out)
    (out / "TEST-REPORT.md").write_text("\n".join(summary) + "\n")
    for src in ["CHANGELOG.md", "docs/review/devices.md", "assets/fonts/OFL.txt"]:
        shutil.copyfile(ROOT / src, out / Path(src).name)
    meta = {"version": v, "commit": sha, "build": url, "platform": kind, "files": hashes(folder)}
    (out / "release.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n")
    # Paths here are relative to the directory containing the extracted Actions artifacts.
    (out / "SHA256SUMS").write_text("".join(f"{data['sha256']}  {name}\n" for name, data in meta["files"].items()))
    if path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(path, "a", encoding="utf-8") as summary_file:
            print(*summary, sep="\n", file=summary_file)


if __name__ == "__main__":
    args = argparse.ArgumentParser()
    args.add_argument("kind", choices=("web", "native"))
    args.add_argument("packages", type=Path)
    args.add_argument("output", type=Path)
    values = args.parse_args()
    collect(values.kind, values.packages, values.output)
