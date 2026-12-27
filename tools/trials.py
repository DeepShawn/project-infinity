#!/usr/bin/env python3
"""Bind both reports to this revision's trial IDs. No network access."""
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parent.parent
TARGETS = {
    "windows-x64": "windows x86_64",
    "macos-arm64": "macos aarch64",
    "linux-x64": "linux x86_64",
    "android": "android x86_64",
    "ios": "ios aarch64",
}


def golden(root=ROOT):
    trials = {}
    for line in (root / "tests/golden.txt").read_text().splitlines():
        row = re.fullmatch(r"([a-z][a-z_0-9-]*) ([0-9a-f]{16})", line)
        if not row or row[1] in trials:
            raise ValueError(f"重复或无效的实验基准 {line!r}")
        trials[row[1]] = row[2]
    if not trials:
        raise ValueError("没有实验基准")
    return trials


def compare(pairs, reference):
    results = {}
    for key, value in pairs:
        if key in results:
            raise ValueError(f"重复实验 {key}")
        if key not in reference or reference[key] != value:
            raise ValueError(f"与基准不符 {key} {value}")
        results[key] = value
    if results != reference:
        raise ValueError(f"遗漏实验 {sorted(reference.keys()-results.keys())}")
    return len(results)


def device(report, target, version, sha, reference):
    system = TARGETS[target]
    heading = re.escape(f"- 掌中无限 {version}（{system}，") + r"\d+·" + re.escape(sha) + "）"
    if len(re.findall("^" + heading + "$", report, re.MULTILINE)) != 1:
        raise ValueError(f"自检来自其他平台或版本 {target}")
    total = len(reference)
    summary = f"**{total}/{total} 成立，{total}/{total} 逐位相同。**"
    if summary not in report.splitlines() or not report.strip().endswith("全部通过。"):
        raise ValueError(f"未完成自检 {target}")
    # A failed or malformed row must never disappear through filtering.
    table = report.partition("|---|---|---|---|---|\n")[2].partition("\n\n")[0]
    records = []
    for line in table.splitlines():
        row = re.fullmatch(r"\| ✓ \| ✓ \| [^|]+ `([a-z_0-9-]+)` \| \d+\.\d+ \| `([a-f0-9]{16})` \|", line)
        if not row:
            raise ValueError(f"自检项目不完整 {target} {line!r}")
        records.append(row.groups())
    return compare(records, reference)


def site(info, version, sha, reference):
    if (info["revision"] != sha or info["build"] != f"{version} · {sha[:7]}"
            or info["complete"] is not True or info["errors"] != []):
        raise ValueError("正式站运行记录与版本不符或未完成")
    if not all(t["ok"] is True and t["same"] is True for t in info["trials"]):
        raise ValueError("正式站存在不一致的项目")
    return compare(((t["id"], t["hash"]) for t in info["trials"]), reference)


def bundle(path, version, sha, reference):
    """Compare the downloaded, compact native evidence without installing a game."""
    with ZipFile(path) as archive:
        def read(name):
            if archive.namelist().count(name) != 1 or archive.getinfo(name).file_size > 1024 * 1024:
                raise ValueError(f"缺少、重复或异常的报告 {name}")
            return archive.read(name)

        meta = json.loads(read("release.json"))
        if (meta["commit"], meta["version"], meta["platform"]) != (sha, version, "native"):
            raise ValueError("归档与当前版本不符")
        results = {}
        for target in TARGETS:
            raw = read(target + ".md")
            folder = "selftest/" if target in ("android", "ios") else ""
            entry = meta["files"][f"proof-{target}/{folder}report.md"]
            if len(raw) != entry["bytes"] or hashlib.sha256(raw).hexdigest() != entry["sha256"]:
                raise ValueError(f"自检报告校验值不符 {target}")
            results[target] = device(raw.decode("utf-8"), target, version, sha, reference)
        return results


if __name__ == "__main__":
    release = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if len(sys.argv) not in (3, 4):
        sys.exit('用法 python3 tools/trials.py live.json 提交标识 [native-evidence.zip]')
    source, commit = sys.argv[1:3]
    if not re.fullmatch("[0-9a-f]{40}", commit):
        raise ValueError("请提供完整的提交标识")
    count = site(json.loads(Path(source).read_text()), release, commit, golden())
    print(f"正式站 {release} · {commit[:7]} 的 {count} 个实验标识和摘要全部匹配")
    if len(sys.argv) == 4:
        for key, matched in bundle(sys.argv[3], release, commit, golden()).items():
            print(f"{key} 的 {matched} 项与正式站一致")
