#!/usr/bin/env python3
"""Independent check for the phase sea. Python 3, standard library only.

Integrate each phase separately with a velocity state and equal and opposite
forces on each edge. No basis fields, f32 tape or covariance approximation.
Print the reference data for game/tests/phase_sea.rs. No engine inputs.
"""
import math
import statistics

WIDTH, HEIGHT = 49, 33
PORTS = ((), (8, 24), (8, 17), (25, 14))
TOWERS = (((37, 16), (38, 9)), ((38, 7), (39, 23)), ((37, 17), (40, 24)))


def point(x, y):
    return y * WIDTH + x


def edges(room, port):
    wet = set(range(WIDTH * HEIGHT))
    if room:
        for y in range(HEIGHT):
            if room == 2 or min(abs(y - 8), abs(y - 24)) > 2:
                wet.remove(point(24, y))
    for y in range(HEIGHT):
        for x in range(WIDTH):
            i = point(x, y)
            if i not in wet:
                continue
            if x and i - 1 in wet:
                yield i - 1, i
            if y and i - WIDTH in wet:
                yield i - WIDTH, i
    for left, right in zip((8, 24), PORTS[port]):
        for offset in range(-2, 3):
            yield point(23, left + offset), point(25, right + offset)


def measure(connections, towers, phase):
    height = [0.] * (WIDTH * HEIGHT)
    velocity = height.copy()
    samples = [[] for _ in towers]
    for tick in range(192):
        velocity = [v * 0.96 for v in velocity]
        for i, j in connections:
            force = 0.36 * (height[j] - height[i])
            velocity[i] += force
            velocity[j] -= force
        velocity[point(6, 7)] += 0.2 * math.cos(math.tau * tick / 24)
        velocity[point(6, 25)] += 0.2 * math.cos(math.tau * (tick + phase) / 24)
        height = [u + v for u, v in zip(height, velocity)]
        if tick >= 144:
            for data, index in zip(samples, towers):
                data.append(height[index])
    return [statistics.pvariance(data) for data in samples]


def main():
    print("room,port,degrees,dark,bright")
    for room, coordinates in enumerate(TOWERS):
        towers = [point(x, y) for x, y in coordinates]
        for port in range(len(PORTS) if room == 2 else 1):
            connections = list(edges(room, port))
            raw = [measure(connections, towers, phase) for phase in range(24)]
            baseline = [statistics.fmean(group) for group in zip(*raw)]
            for phase, powers in enumerate(raw):
                values = [
                    "-" if ref < 1e-6 else math.floor(p * 100 / ref + 0.5)
                    for p, ref in zip(powers, baseline)
                ]
                print(room, port, 15 * phase, *values, sep=",")


if __name__ == "__main__":
    main()
