"""Separate two simultaneous knocks by direct forward modelling.

Independent of the Rust mirror, its frame cache, shuffling and time reversal.
Uses the existing Python shoreline and computes every source position once.
The receiver record is checked as bytes before any reported score is trusted.
"""
import json
import math
import struct
import sys
from functools import lru_cache

if __package__:
    from .phase_sea import WIDTH, HEIGHT, edges, point
else:
    from phase_sea import WIDTH, HEIGHT, edges, point

TICKS, PAD = 144, 8
PEAK = 30000
SOURCES = [point(28+4*x, 4+4*y) for y in range(7) for x in range(5)]
EARS = (point(6, 16), point(6, 7))
STAGES = [(0, 0, 7), (0, 4, 23), (3, -5, 11)]


def require(ok, why):
    if not ok:
        raise ValueError(why)


def impulse(graph, src):
    """Apply opposite forces on each undirected edge, then integrate velocity."""
    position = [0.]*(WIDTH*HEIGHT)
    velocity = position.copy()
    curve = []
    for step in range(TICKS):
        velocity = [.995*v for v in velocity]
        for i, j in graph:
            change = .36*(position[j]-position[i])
            velocity[i] += change
            velocity[j] -= change
        if step < 2:
            velocity[src] += 1-2*step
        position = [p+v for p, v in zip(position, velocity)]
        curve.extend((position[EARS[0]], position[EARS[1]]))
    return curve


@lru_cache(maxsize=5)
def templates(stage, port):
    graph = list(edges(stage, port))
    return [impulse(graph, i) for i in SOURCES]


def quantize(signal, offset):
    gain = PEAK/max(map(abs, signal))
    out = [0]*(2*TICKS+4*PAD)
    for i, v in enumerate(signal):
        sample = abs(v)*gain
        require(abs((sample % 1)-.5) > 1e-7, "PCM rounding margin")
        out[i+2*(PAD+(i % 2)*offset)] = int(math.copysign(sample+.5, v))
    return out


def window(raw, shift=0, stereo=True):
    return [raw[i+2*(PAD+shift*(i % 2))]/PEAK if stereo or i % 2 == 0 else 0.
            for i in range(2*TICKS)]


def encode(raw):
    return struct.pack(f"<{len(raw)}h", *raw).hex()


def dot(a, b):
    return sum(map(float.__mul__, a, b))


def unit(v):
    scale = 1/math.sqrt(dot(v, v))
    return [x*scale for x in v]


def cos(a, b):
    return dot(unit(a), unit(b))


def row(stream, label, count):
    line = stream.readline(4096)
    fields = line.split()
    require(line.endswith("\n") and len(fields) == count and fields[0] == label, "Missing or invalid "+label)
    return fields[1:]


def single(stream, stage):
    port, shift, source = STAGES[stage]
    raw = quantize(templates(stage, port)[source], shift)
    require(row(stream, "single", 3) == [str(stage), encode(raw)], "Wrong single recording")
    errors = []
    n = 0
    solved = []
    for connection in ([1, 2, 3] if stage == 2 else [0]):
        all_sites = templates(stage, connection)
        for both, late in ([(False, 0), (True, 0)] if stage == 0 else [(True, v) for v in range(-8, 9)]):
            fields = row(stream, "trial", 40)
            clip = window(raw, late, both)
            expected = [cos(clip, v if both else [x if j%2 == 0 else 0. for j, x in enumerate(v)]) for v in all_sites]
            found = [i for i, v in enumerate(expected) if v >= .997]
            if len(found) == 1:
                solved.append([connection, late, found[0]])
            require(list(map(int, fields[:4])) == [connection, int(both), late, len(found)], "Calibration")
            for a, b in zip(expected, fields[4:], strict=True):
                err = abs(a-float(b))
                require(err <= 5e-12, "Single score")
                errors.append(err)
            n += 1
    require(solved == [[port, shift, source]], "Wrong one-source solutions")
    return dict(configurations=n, samples=len(errors), worst=max(errors))


def solve(corr, gram, lengths, anchor, faint):
    # Solve the two-column normal equations, using column-normalised
    # responses. This also gives the energy left by a one-emitter fit.
    rho = gram[anchor][faint]
    det = 1-rho*rho
    a, b = corr[anchor], corr[faint]
    left = (a-b*rho)/det
    right = (b-a*rho)/det
    require(left > 0 and right > 0, "Incorrect polarity")
    remaining = 1.-a*a
    conditional = right * math.sqrt(det/remaining)
    relative = right/left * lengths[anchor]/lengths[faint]
    return remaining, conditional, relative


def pairs(stream, stage):
    port, offset, _ = STAGES[stage]
    bank = templates(stage, port)
    lengths = [math.sqrt(dot(h, h)) for h in bank]
    normalized = [unit(h) for h in bank]
    gram = [[dot(a, b) for b in normalized] for a in normalized]
    checks = hidden = negative = 0
    rank_max = max_error = wrong_peak = 0
    correct_min = 1.
    ratio_error = 0.
    for i, loud in enumerate(bank):
        for j, faint in enumerate(bank):
            if i == j:
                continue
            fields = row(stream, "pair", 16)
            record = quantize([x+.25*y for x, y in zip(loud, faint)], offset)
            require(fields[-1] == encode(record), f"Interference {stage} {i} {j}")
            w = unit(window(record, offset))
            raw = [dot(w, g) for g in normalized]
            rank = 1+sum(x > raw[j] for x in raw)
            require(raw.index(max(raw)) == i, "Wrong strongest source")
            require(list(map(int, fields[:4])) == [stage, i, j, rank], "Incorrect rescue or rank")
            remaining, confidence, ratio = solve(raw, gram, lengths, i, j)
            backward = solve(raw, gram, lengths, j, i)
            correct_min = min(correct_min, confidence, backward[1])
            ratio_error = max(ratio_error, abs(ratio/.25-1), abs(backward[2]/4-1))
            # Normalisation cancels after quantising a second time. Rebuild
            # the wave emitted by the receiver for the final heat map.
            remainder = quantize([v-raw[i]*x for v, x in zip(w, normalized[i])], 0)
            focus = cos(window(remainder), faint)
            reverse = quantize([v-raw[j]*x for v, x in zip(w, normalized[j])], 0)
            predictions = [raw[i], raw[j], remaining, confidence, ratio, focus,
                           *backward, cos(window(reverse), loud)]
            for e, t in zip(predictions, fields[4:-1], strict=True):
                err = abs(e-float(t))
                require(err < 5e-10, f"Pair score {stage} {i} {j} expected {e} got {t}")
                max_error = max(max_error, err)
            # Try every two-tower explanation, not only the strongest first.
            # Reject any impostor supported by two positive coefficients.
            for a, x in enumerate(raw):
                norm = 1.-x*x
                for b, y in enumerate(raw):
                    if a == b or (a == i and b == j) or (a == j and b == i):
                        continue
                    cross = gram[a][b]
                    if x > y*cross and y > x*cross:
                        wrong_peak = max(wrong_peak, (y-x*cross)/math.sqrt(norm*(1.-cross*cross)))
            checks += 1
            hidden += int(rank > 2)
            negative += int(raw[j] < 0)
            rank_max = max(rank_max, rank)
    require(0 < wrong_peak < .9999 <= correct_min, "Insufficient separation")
    require(ratio_error < .001, "Estimated amplitude wrong by more than 0.1%")
    return dict(pairs=checks, buried=hidden, last=rank_max, negative=negative,
                directions=2*checks, relative_error=ratio_error,
                strongest_wrong=wrong_peak, weakest_right=correct_min, max_error=max_error)


def check(stream):
    answer = []
    for stage in range(3):
        ordinary = single(stream, stage)
        two = pairs(stream, stage)
        answer.append(dict(room=stage, one=ordinary, two=two))
    require(not stream.read(1), "Trailing rows after final shore")
    return answer


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin), indent=2))
