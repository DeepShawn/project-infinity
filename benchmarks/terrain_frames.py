"""Compare lower medians of two lab runs. Keep command traces separate from timings."""
import json
from math import ceil, isfinite
from pathlib import Path
import sys


def require(test, label):
    if not test:
        raise ValueError(label)


def lower(values):
    return sorted(values)[(len(values)-1)//2]


def collect(profile, slot, mode):
    count = 16 if mode == "trace" else 24
    require(profile["mode"] == mode and profile["tier"] == 0 and profile["count"] == count
            and profile["warmup"] == 64, "sampling conditions")
    require({e["id"] for e in profile["entries"]} == {3, 4} and len(profile["entries"]) == 2,
            "missing or duplicate camera")
    version = {"before": "0.50.0", "after": "0.51.0"}[slot]
    result = {}
    for entry in profile["entries"]:
        rows = entry["samples"]
        require(len(rows) == count and entry["build"].startswith(version+" · "), "version or sample count")
        first = rows[0]["stats"]["submitted"]
        view = entry["id"]
        # The two fixed lab views settle before capture. A different LOD,
        # even for one frame hidden by the median, needs a new run.
        geometry = set()
        for i, row in enumerate(rows):
            s = row["stats"]
            require(s["backend"] == "Gl" and s["submitted"] == first+i and s["tier"] == 0, "frame gap or tier")
            require(all(isfinite(row[k]) for k in ("dt", "frameMs")) and row["dt"] > 0 and row["frameMs"] >= 0,
                    "invalid interval")
            tiles, drawn = s["terrain"], s["terrainDrawn"]
            require(type(tiles) is int and type(drawn) is int and 0 < drawn <= tiles, "no ground")
            whole, parts = drawn, drawn*4
            if slot == "after":
                limit, parts = s["pieceLimit"], s["pieces"]
                require(type(limit) is int and type(parts) is int and limit % 4 == 0
                        and 4*drawn <= limit <= 4*tiles and drawn <= parts <= 4*drawn
                        and s["terrainIndices"] == 1728*parts, "partial tiles")
                whole = limit//4
            geometry.add((tiles, whole, drawn, parts))
            if mode == "trace":
                expected = s["terrainIndices"] if slot == "after" else 6912*s["terrainDrawn"]
                require(row["patches"] == s["terrainDrawn"] and row["terrainIndices"] == expected
                        and sum(t["vertices"] for t in row["draw"].values()) >= expected, "browser draw trace")
            else:
                require("draw" not in row and "patches" not in row and "terrainIndices" not in row, "instrumented timer")
        dims = {(s["width"], s["height"], s["gpu"]) for s in (row["stats"] for row in rows)}
        require(len(dims) == 1, "resolution changed")
        width, height, gpu = dims.pop()
        require(len(geometry) == 1, "terrain changed during capture")
        candidates, whole, drawn, parts = geometry.pop()
        d = dict(name=entry["name"], gpu=gpu, pixels=[width, height], build=entry["build"],
                 candidates=candidates, coarse=whole, submitted_tiles=drawn, quarters=parts)
        if mode == "trace":
            d.update(calls=lower([row["patches"] for row in rows]),
                     indices=lower([row["terrainIndices"] for row in rows]),
                     references=lower([sum(t["vertices"] for t in row["draw"].values()) for row in rows]))
            require([entry["patches"], entry["terrainIndices"], entry["vertices"]]
                    == [d["calls"], d["indices"], d["references"]], "draw summaries")
        else:
            delay = sorted(row["dt"] for row in rows)
            require(entry["median"] == lower(delay) and entry["frame"] == lower([r["frameMs"] for r in rows]),
                    "timing summaries")
            d.update(median_ms=round(lower(delay), 3), p90_ms=round(delay[ceil(.9*count)-1], 3),
                     frame_ms=round(lower([r["frameMs"] for r in rows]), 3))
        result[view] = d
    return result


def compare(profiles):
    settings = profiles["before-trace"]["settings"]
    browser = profiles["before-trace"]["browser"]
    require(settings["viewport"] == {"width": 360, "height": 720} and settings["deviceScaleFactor"] == 1
            and settings["isMobile"] and settings["hasTouch"], "viewport")
    out = {"browser": browser, "settings": settings}
    for slot in ("before", "after"):
        for mode in ("trace", "timing"):
            key = f"{slot}-{mode}"
            profile = profiles[key]
            require(profile["browser"] == browser and profile["settings"] == settings, "different browser")
            out[key] = collect(profile, slot, mode)
    for view in (3, 4):
        for slot in ("before", "after"):
            for field in ("build", "submitted_tiles", "quarters"):
                require(out[f"{slot}-trace"][view][field] == out[f"{slot}-timing"][view][field],
                        field + " changed between modes")
        for field in ("name", "pixels", "gpu", "candidates", "coarse"):
            require(all(out[key][view][field] == out["before-trace"][view][field]
                        for key in ("before-timing", "after-timing", "after-trace")), "unmatched " + field)
    return out


if __name__ == "__main__":
    root = Path(sys.argv[1])
    results = {k: json.loads((root/k/"profile.json").read_bytes())
               for k in ("before-trace", "after-trace", "after-timing", "before-timing")}
    print(json.dumps(compare(results), indent=2, sort_keys=True, ensure_ascii=False))
