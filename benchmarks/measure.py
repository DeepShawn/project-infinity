#!/usr/bin/env python3
"""Run the same Rust benchmarks used by the in-game lab, save each measurement."""
import argparse
import datetime
import hashlib
import json
import math
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def read_run(text):
    rows = {}
    for line in text.splitlines():
        label, count, unit, task = line.split(maxsplit=3)
        rate = float(count)
        if not math.isfinite(rate) or rate <= 0 or label in rows:
            raise ValueError(f"无效或重复的测量 {label}")
        rows[label] = (rate, unit, task)
    if not rows:
        raise ValueError("没有读到测量结果")
    return rows


def results(batches):
    reference = batches[0]
    if not all(r.keys() == reference.keys() for r in batches):
        raise ValueError("各次基准的项目不同")
    out = {}
    for key, (_, unit, name) in reference.items():
        if not all(r[key][1:] == (unit, name) for r in batches):
            raise ValueError("基准的项目名或单位不同")
        values = [r[key][0] for r in batches]
        out[key] = dict(unit=unit, name=name, samples=values, median=median(values),
                        minimum=min(values), maximum=max(values))
    return out


def output(argv):
    return subprocess.check_output(argv, encoding="utf8", cwd=ROOT).strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--passes", type=int, default=5)
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "measured")
    parser.add_argument("--binary", type=Path, help="使用单独构建的 lab 可执行文件")
    args = parser.parse_args()
    if not 1 <= args.passes <= 100:
        parser.error("轮次须在 1 至 100 之间")
    if args.binary is None:
        # Use Cargo's artifact path even with a custom target-dir or a cross-compile suffix.
        stream = output(["cargo", "build", "--locked", "--release", "-p", "inf-game", "--example", "lab", "--message-format=json"])
        artifacts = [json.loads(line) for line in stream.splitlines()]
        exe = Path(next(a["executable"] for a in artifacts
                        if a.get("executable") and a["target"]["name"] == "lab"))
    else:
        exe = args.binary.resolve()
    before = hashlib.sha256(exe.read_bytes()).hexdigest()
    batches = []
    for i in range(args.passes):
        print(f"第 {i + 1}/{args.passes} 轮", flush=True)
        batches.append(read_run(output([str(exe), "bench"])))
    if hashlib.sha256(exe.read_bytes()).hexdigest() != before:
        raise SystemExit("基准程序在测量中途已改变")
    runs = results(batches)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    env = dict(utc=datetime.datetime.now(datetime.UTC).isoformat(timespec="seconds"), version=version,
               system=platform.system(), arch=platform.machine(), kernel=platform.release(),
               rust=output(["rustc", "--version"]), logical_cpus=os.cpu_count(), sha256=before)
    if (ROOT / ".git").exists():
        env["head"] = output(["git", "rev-parse", "HEAD"])
        env["changed"] = bool(output(["git", "status", "--porcelain"]))
    meta = dict(environment=env, trials=runs)
    rows = [f"# 单线程模拟基准 · {version}", "",
            f"{env['utc']} · {env['system']} {env['arch']} · {env['rust']}", "",
            f"每项每轮先预热一次，再测量约半秒。共 {args.passes} 轮。数值越高，单位时间完成的工作越多。",
            "同一机器的其他负载、频率和温度会影响结果。这里没有计入渲染、输入和显示时间。", "",
            "| 实验 | 单位 | 中位数 | 最低 | 最高 |", "|---|---|---:|---:|---:|"]
    for result in runs.values():
        rows.append("| {name} | {unit} | {median:.1f} | {minimum:.1f} | {maximum:.1f} |".format(**result))
    rows.extend(["", f"可执行文件 SHA-256 为 `{before}`。", "", "[查看逐轮记录](samples.json)"])
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "samples.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
    (args.out / "results.md").write_text("\n".join(rows) + "\n", encoding="utf8")
    print(*rows, sep="\n")


if __name__ == "__main__":
    main()
