"""Cross-check the submitted terrain tables against full-tile and pixel baselines."""
import json
from pathlib import Path
import re
import sys

GPU = r"quarters GPU (\d+) loaded (\d+) whole (\d+) kept (\d+) full (\d+) indices (\d+) -> (\d+)"
FILM = r"height (\d+), omitted (\d+)/(\d+), colors (\d+), changed pixels (\d+)"
CPU = r"quarters CPU (\d+) loaded (\d+) whole (\d+) kept (\d+) colours (\d+) changed (\d+)"
HEIGHTS = {13000, 720, 2300}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def readings(pattern, text, heights):
    rows = {}
    for line in text.splitlines():
        if m := re.fullmatch(pattern, line.strip()):
            y, *values = map(int, m.groups())
            require(y not in rows, "duplicate camera")
            rows[y] = values
    require(rows.keys() == heights, "camera set")
    return rows


def diagonals(text, backend):
    pattern = rf"diagonal {backend} mask (\d+) terrain (\d+) changed (\d+)"
    corners = readings(pattern, text, {6, 9})
    for pixels, changed in corners.values():
        # Compare against the sky, then against the original full tile.
        require(100 < pixels <= 256 * 192, "blank or invalid corner")
        require(changed == 0, "diagonal pixels")
    return corners


def verify(gpu, cpu):
    require(set(gpu) == {"vulkan", "gl"}, "two paths")
    result = {}
    for api, text in gpu.items():
        prefix = "Gl / " if api == "gl" else "Vulkan / "
        require(sum(s.startswith(prefix) for s in text.splitlines()) == 1, "adapter identity")
        require("test result: ok. 1 passed; 0 failed" in text and "test result: FAILED" not in text, "gpu run")
        stats = readings(GPU, text, HEIGHTS)
        film = readings(FILM, text, HEIGHTS)
        for h, (loaded, whole, kept, full, before, after) in stats.items():
            skip, total, colours, diff = film[h]
            require(total == loaded == 49 and whole == total-skip, "whole-tile count")
            require(0 <= full <= kept <= whole < total, "draw count")
            require(colours > 80 and diff == 0, "pixel baseline")
            require(before == 6912*whole and after % 1728 == 0, "index range")
            parts = after // 1728
            require(4*full+(kept-full) <= parts <= 4*full+3*(kept-full), "partial quarters")
            require(kept > 0 and after <= before, "empty or inflated")
        require(any(v[-1] < v[-2] for v in stats.values()), "no partial savings")
        require(any(v[-1] == v[-2] for v in stats.values()), "full view absent")
        if result:
            require(result["indices"] == stats, "geometry differs")
        result["indices"] = stats
        result[api] = film
    paper = readings(CPU, cpu, HEIGHTS | {90, 50000, 300000})
    require("test result: ok." in cpu and "0 failed" in cpu and "test result: FAILED" not in cpu, "paper run")
    for n, m, q, colours, diff in paper.values():
        require(n == 49 and 0 < m <= n and 0 < q <= m*4, "paper quarters")
        require(colours > 10 and diff == 0, "paper pixels")
    require(any(q < m*4 for _, m, q, _, _ in paper.values()), "paper unchanged")
    for h, (loaded, whole, _, _, _, indices) in result["indices"].items():
        require(paper[h][:3] == [loaded, whole, indices // 1728], "paper and GPU coverage")
    result["paper"] = paper
    result["diagonal"] = {api: diagonals(text, "GPU") for api, text in gpu.items()}
    result["diagonal"]["paper"] = diagonals(cpu, "CPU")
    return result


if __name__ == "__main__":
    vk, gl, paper = (Path(p).read_text() for p in sys.argv[1:])
    print(json.dumps(verify({"vulkan": vk, "gl": gl}, paper), indent=2, sort_keys=True))
