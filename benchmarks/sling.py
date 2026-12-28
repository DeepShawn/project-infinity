"""Check all launches with an independent integrator using the same sampled star positions.

cargo run --quiet --locked -p inf-game --example sling | python3 benchmarks/sling.py
The Rust side supplies two sampled histories and the results being tested, not
the inputs, target tables, accelerations, collision routines or integrator.
"""
from collections import Counter
import json
import math
import sys

STEP = 1 / 240
CELLS = 41
DISTANCE = 1.72
DANGER = 0.16
GOALS = ((2, 2), (10, 11), (11, 1))
DELAYS = (0, 30, 45)


def boundary(point, movement, radius, top, entering):
    """Bisect a monotone crossing up to the closest point or end of a step."""
    lo = 0.0
    hi = top
    for _ in range(45):
        mid = (lo + hi) / 2
        if (abs(point + mid * movement) <= radius) == entering:
            hi = mid
        else:
            lo = mid
    return (hi + lo) / 2


def integrate(chain, world, x, y):
    # Position Verlet with complex positions in the x,z plane. No velocity
    # is carried between samples. The first step uses the given velocity.
    gm = 4 * math.pi**2 * (1, 0.88)[world]
    p = -1.56j
    v0 = complex((x - 20) * 0.55, 1 + y * 0.425)
    previous = None
    for step, (start, finish) in enumerate(zip(chain, chain[1:])):
        pull = sum((s - p) / ((abs(s - p)**2 + 0.08**2)**1.5) for s in start)
        amount = STEP**2 * gm * pull
        end = p + STEP * v0 + amount / 2 if previous is None else 2 * p - previous + amount
        drift = end - p
        touches = []
        if abs(end) >= DISTANCE:
            t = boundary(p, drift, DISTANCE, 1.0, False)
            pos = p + t * drift
            angle = math.degrees(math.atan2(pos.real, pos.imag))
            gate = math.floor((angle + 15) / 30) % 12
            touches.append((t, 1, gate))
        for number, (start_star, end_star) in enumerate(zip(start, finish)):
            near = p - start_star
            motion = (end - end_star) - near
            # Project the origin onto the segment. A start inside a disc
            # counts immediately, even if the probe is already leaving.
            if abs(near) <= DANGER:
                touches.append((0.0, 0, 12 + number))
                continue
            if not motion:
                continue
            closest = min(1.0, max(0.0, -(near / motion).real))
            if abs(near + closest * motion) <= DANGER:
                contact = boundary(near, motion, DANGER, closest, True)
                touches.append((contact, 0, 12 + number))
        if touches:
            fraction, _, code = min(touches)
            return code, step + fraction, p + fraction * drift
        previous, p = p, end
    return 15, 180.0, p


def check(stream):
    histories = ([], [])
    samples = {}
    bursts = {}
    for row in stream:
        key, *fields = row.split()
        if key == "S":
            world, tick = map(int, fields[:2])
            coords = list(map(float, fields[2:]))
            assert world in (0, 1) and tick == len(histories[world])
            assert len(coords) == 6 and all(map(math.isfinite, coords))
            histories[world].append(tuple(map(complex, coords[::2], coords[1::2])))
        elif key == "R":
            assert len(fields) == 16
            room, x, y, dx, dy = map(int, fields[:5])
            patch = bursts.setdefault((room, x, y), {})
            assert (dx, dy) not in patch
            patch[dx, dy] = (float(fields[5]), int(fields[6]), int(fields[7]), fields[8:12], fields[12:])
        else:
            assert key == "F" and len(fields) == 13
            room, x, y, mask, solved = map(int, fields[:5])
            assert (room, x, y) not in samples
            samples[room, x, y] = (mask, solved, fields[5:9], fields[9:])
    assert len(samples) == 3 * CELLS**2
    assert list(map(len, histories)) == [241, 241]
    assert histories[0][0] == histories[1][0]
    assert histories[0][1] != histories[1][1]
    highest_t = highest_r = 0.0
    launches = []
    for room, goals in enumerate(GOALS):
        tracks = [histories[0][:181], histories[1][DELAYS[room]:DELAYS[room]+181]]
        masks = {}
        outcomes = Counter()
        for y in range(CELLS):
            for x in range(CELLS):
                mask, _, *results = samples[room, x, y]
                expected = 0
                for world, (ident, when, a, b) in enumerate(results):
                    code, tick, pos = integrate(tracks[world], world, x, y)
                    assert code == int(ident), (room, x, y, world, ident, code)
                    dt = abs(tick - float(when))
                    dr = abs(pos - complex(float(a), float(b)))
                    assert dt < 1e-5 and dr < 1e-6, (room, x, y, world, dt, dr)
                    highest_t = max(highest_t, dt)
                    highest_r = max(highest_r, dr)
                    outcomes["gate" if code < 12 else "hot" if code < 15 else "drifting"] += 1
                    expected |= int(code == goals[world]) << world
                assert mask == expected
                masks[x, y] = expected
        passed = set()
        for (x, y), mask in masks.items():
            cross = ((x-1, y), (x+1, y), (x, y-1), (x, y+1))
            win = mask == 3 and (room != 2 or all(masks.get(k) == 3 for k in cross))
            assert samples[room, x, y][1] == win
            if win:
                passed.add((x, y))
        cells = Counter(masks.values())
        launches.append(dict(room=room + 1, outcomes=dict(outcomes), masks=[cells[k] for k in range(4)],
                             solutions=len(passed)))
    anchors = (((29, 20), (34, 26), (39, 39), (33, 36), (0, 40)),
               ((14, 20), (16, 4), (13, 28), (0, 0)),
               ((25, 17), (21, 35), (17, 18), (21, 34), (40, 5)))
    assert set(bursts) == {(i, *aim) for i, spots in enumerate(anchors) for aim in spots}
    rain = []
    for (room, x, y), patch in sorted(bursts.items()):
        tracks = [histories[0][:181], histories[1][DELAYS[room]:DELAYS[room]+181]]
        offsets = {(a, b) for a in range(-4, 5) for b in range(-4, 5)
                   if 0 <= x + a / 8 <= 40 and 0 <= y + b / 8 <= 40}
        assert set(patch) == offsets
        duration = 0.
        masks = Counter()
        for (a, b), (last, half, end, *results) in patch.items():
            expected = midway = 0
            for world, (ident, when, u, v) in enumerate(results):
                code, tick, pos = integrate(tracks[world], world, x + a / 8, y + b / 8)
                duration = max(duration, tick)
                dt = abs(tick - float(when))
                dr = abs(pos - complex(float(u), float(v)))
                assert code == int(ident) and dt < 1e-5 and dr < 1e-6, (room, x, y, a, b, world, dt, dr)
                highest_t = max(dt, highest_t)
                highest_r = max(dr, highest_r)
                if code == GOALS[room][world]:
                    expected |= 1 << world
                    if tick <= last / 2:
                        midway |= 1 << world
            assert (half, end) == (midway, expected)
            masks[expected] += 1
        assert all(abs(drop[0] - duration) < 1e-5 for drop in patch.values())
        rain.append(dict(room=room+1, aim=[x, y], pairs=len(patch),
                         duration=duration, masks=[masks[i] for i in range(4)]))
    return dict(paths=2 * len(samples), rain_paths=2 * sum(len(p) for p in bursts.values()),
                max_error_ticks=highest_t, max_error_au=highest_r, launches=launches, rain=rain)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable all reference checks.")
    print(json.dumps(check(sys.stdin), indent=2))
