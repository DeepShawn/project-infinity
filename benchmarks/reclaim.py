"""Summarize an exported, uninterrupted six-view endurance run.

Usage: python3 -B benchmarks/reclaim.py path/to/report.json
Compare groups with the same scene dimensions and attachment format.
Only payload and successful submissions are measured, never physical VRAM.
"""
from collections import Counter
import json
from pathlib import Path
import sys


def require(value, message):
    if not value:
        raise ValueError(message)


def summarize(report):
    require(report["schema"] == "infinity-lab/1" and report["quick"] is False, "需要未加速的实验室报告")
    phase, marks = report["sessions"]["endurance"], report["marks"]
    require(phase["state"] == "complete" and phase["requestedMinutes"] >= 10
            and phase["elapsed"] >= phase["requestedMinutes"] * 60000
            and marks and marks[-1]["minute"] >= phase["requestedMinutes"], "需要完整的十分钟或更长记录")
    require(len(report["views"]) >= 6 and set(report["views"]) == {p["view"] for p in marks}, "场景覆盖不全")
    samples, pairs = [], []
    for i, p in enumerate(marks):
        w, h, size, idle = (p[k] for k in ("lensWidth", "lensHeight", "lensBytes", "lensIdle"))
        require(all(type(n) is int and n >= 0 for n in (w, h, size, idle))
                and idle < 120 and max(w, h) <= 16384, "透镜计数超出范围")
        require((size == idle == w == h == 0) or (size and size in (w*h*4, w*h*8)), "纹理尺寸不符")
        require(p["frames"] >= 2 and p["elapsed"] >= 11995 and
                abs(1000 * p["frames"] / p["elapsed"] - p["fps"]) < 1e-6, "提交计数与时间不符")
        if p["view"] == "黑洞之宴":
            require(w >= p["width"] > 0 and h >= p["height"] > 0 and idle == 0, "未采集到完整的黑洞画面")
            samples.append([i + 1, p["width"], p["height"], w, h, size, size // (w*h)])
        if i and p["view"] == "宇宙网" and marks[i-1]["view"] == "黑洞之宴":
            # With slow devices the next scene may have rendered fewer than
            # 120 frames. Keep that observation visible even when nonzero.
            pairs.append([i, i + 1, p["frames"], size, idle])
    require(pairs, "没有相邻的黑洞与宇宙网记录")
    last = [p["memory"] for p in marks[samples[0][0]-1:]]
    return dict(build=report["build"], viewport=report["viewport"],
                backends=sorted({p["backend"] for p in marks}),
                elapsedMs=round(phase["elapsed"]), samples=len(marks),
                counts=dict(Counter(p["view"] for p in marks)),
                submitted=sum(p["frames"] for p in marks),
                wasmRangeFromFirstLens=[min(last), max(last)], lens=samples, followingWeb=pairs)


if __name__ == "__main__":
    print(json.dumps(summarize(json.loads(Path(sys.argv[1]).read_bytes())), ensure_ascii=False, indent=2))
