"""Independent all-dial quadrature and receiver search for the return clock.

Run cargo run --locked -q -p inf-game --example clock | python3 benchmarks/clock.py
after installing the single pinned high-precision test dependency in optics.txt.
"""
from collections import defaultdict
import json
import math
from pathlib import Path
import sys

from mpmath import mp


mp.dps = 65
CRITICAL = 3 * mp.sqrt(3) / 2
PI = mp.pi
LAPSE = mp.sqrt(mp.mpf(4) / 5)


def legendre(n):
    abscissa, weight = mp.gauss_quadrature(n, "legendre")
    return [((x + 1) / 2, w / 2) for x, w in zip(abscissa, weight)]


def orbit(radius, b, nodes):
    # (du/dphi)^2 = u^3 - u^2 + 1/b^2. The orbit turns at the
    # smaller positive root of the cubic. Integrate launch to turn and
    # double by symmetry, without relying on any of the engine's samples.
    theta = mp.acos(1 - 27 / (2*b*b)) / 3
    neg, lo, hi = sorted((1 + 2*mp.cos(theta + i*2*PI/3))/3 for i in range(3))
    assert neg < 0 < 1/radius < lo < hi
    # u = lo - (hi-lo)*sinh(t)^2 cancels both close roots.
    # t = span*(1-x^2) resolves the clock near launch at large r.
    span = mp.asinh(mp.sqrt((lo - 1/radius) / (hi - lo)))
    angle, clock = 0, 0
    for x, weight in nodes:
        u = lo - (hi - lo)*mp.sinh(span*(1 - x*x))**2
        dphi = 8*weight*span*x/mp.sqrt(u - neg)
        angle += dphi
        clock += dphi/(b*u*u*(1-u))
    return angle, clock, clock*mp.sqrt(1-1/radius), 1/lo


def windows(samples):
    # Route the receiver independently of the game's Reading::from.
    # Enumerate every blue setting, then bound the viable delays by the
    # station clocks. Only two adjacent delay settings could be candidates.
    out = set()
    speed = 1/mp.sqrt(250)/LAPSE
    gate = mp.mpf("0.08")
    for i, (angle, _, first, _) in samples.items():
        if abs(angle - 2*PI) <= gate:
            out.add((0, i, 1, 0))
        for stage, target in [(1, 3*PI), (2, 4*PI + first*speed)]:
            if abs(angle-target) > gate:
                continue
            for j, (turn, _, latter, _) in samples.items():
                low = math.floor((first - latter)*4)
                for delay in (low, low+1):
                    if not 0 <= delay <= 144:
                        continue
                    second = latter + mp.mpf(delay)/4
                    want = PI if stage == 1 else 2*PI-second*speed
                    if abs(turn-want) <= gate and abs(second-first) <= mp.mpf(1)/8:
                        out.add((stage, i, j, delay))
    return out


def lab(samples, contacts):
    # Recreate the lab's non-cryptographic replay checksum from independent
    # integrals, without copying the flight or ring data from the Rust run.
    a, b = samples[292], samples[35]
    first, second = a[2], b[2]+29
    seconds = 8*PI**2*400*31_557_600 / mp.mpf("632.41077")**3
    values = [(a[0],6), (first,6), (b[0],6), (second,6), (seconds,4),
              (seconds/8,4), (abs(first-second-mp.mpf("0.25")),6)]
    mask = (1 << 64) - 1

    def mix(z):
        z = ((z ^ (z >> 30))*0xbf58476d1ce4e5b9) & mask
        z = ((z ^ (z >> 27))*0x94d049bb133111eb) & mask
        return z ^ (z >> 31)

    state = 0xcbf29ce484222325
    for i in (292, 35):
        delay = 29 * mp.sqrt(mp.mpf(5)/6) if i == 35 else 0
        for t in contacts[i]:
            values.append((t+delay,5))
    for v, digits in values:
        rotated = ((state << 5) & mask) | (state >> 59)
        state = (mix(rotated ^ int(mp.nint(v*10**digits))) * 0x9e3779b97f4a7c15) & mask
    return f"{mix(state):016x}"


def main(stream):
    nodes = legendre(72)
    fine = legendre(108)
    names = ["angle", "coordinate", "local", "closest"]
    maxima = {k: defaultdict(float) for k in ["dials", "limits"]}
    errors = defaultdict(float)
    local_readings = {}
    samples, seen, accepted = {}, set(), set()
    rings, impacts, contacts = set(), {}, 0
    ring_errors = defaultdict(float)
    stresses = 0
    for raw in stream:
        row = raw.split()
        if row[0] == "ring":
            i = int(row[1])
            r, scale, *values = (mp.mpf(float(k)) for k in row[2:])
            assert i in samples and mp.mpf("1.5") <= r < 5
            assert (i, r) not in rings
            rings.add((i, r))
            lapse = mp.sqrt(1-1/r)
            assert abs(scale - lapse/LAPSE) < mp.mpf("1e-14")
            phi, t, _, near = samples[i]
            ordered = [mp.mpf("1.5"), 2, 3, mp.mpf("4.875")]
            if r not in ordered:
                assert abs(r - near - mp.mpf("1e-6")) < mp.mpf("1e-9")
            if r < near:
                assert not values
                continue
            assert len(values) == 4 and all(mp.isfinite(x) for x in values)
            contacts += 1
            # The interior arc is independently a round trip from r. The
            # difference with the outer arc gives twice the time to ingress.
            arc, dt, _, _ = orbit(r, impacts[i], nodes)
            want = [(phi-arc)/2, (t-dt)*lapse/2, (phi+arc)/2, (t+dt)*lapse/2]
            if i in (292, 35) and r == 3:
                local_readings[i] = [want[1], want[3]]
            for k, x in enumerate(values):
                key = "angle" if k%2 == 0 else "time"
                ring_errors[key] = max(ring_errors[key],float(abs(x-want[k])))
            continue
        if row[0] == "accept":
            assert len(row) == 5
            item = tuple(map(int, row[1:]))
            assert item not in accepted
            accepted.add(item)
            continue
        assert len(row) == 8 and row[0] == "ray"
        i = int(row[1])
        r, b, *actual = [mp.mpf(float(k)) for k in row[2:]]
        assert all(mp.isfinite(k) for k in [r,b,*actual])
        assert 3 <= r <= 16 and CRITICAL < b < r/mp.sqrt(1 - 1/r)
        assert (r,b) not in seen
        seen.add((r,b))
        ref = orbit(r, b, nodes)
        if i:
            assert i not in samples and r == 5
            # Recompute the impact scale from the integer knob, in real
            # arithmetic. The flight itself is tested at its actual binary64 b.
            expected = CRITICAL + (5/LAPSE-CRITICAL)*mp.power(10,-mp.mpf(i)/48)
            assert abs(b-expected) <= mp.mpf("3e-15")
            samples[i] = ref
            impacts[i] = b
        else:
            stresses += 1
        if not i or i in (1, 32, 35, 99, 165, 292, 320):
            for name, a, q in zip(names,ref,orbit(r,b,fine)):
                errors[name] = max(errors[name],float(abs(a-q)))
        bucket = maxima["dials" if i else "limits"]
        for name, a, q in zip(names,actual,ref):
            bucket[name] = max(bucket[name],float(abs(a-q)))
    assert set(samples) == set(range(1,321)) and stresses == 36
    solved = windows(samples)
    result = {"lab":lab(samples,local_readings), "settings":len(samples), "boundaries":stresses, "max_error":maxima,
              "ring_samples":len(rings), "ring_hits":contacts, "max_ring_error":ring_errors,
              "quadrature_difference":errors,
              "solutions":[sum(x[0]==j for x in solved) for j in range(3)],
              "accepted":sorted(accepted),
              "missing":sorted(solved-accepted), "unexpected":sorted(accepted-solved)}
    print(json.dumps(result,indent=2,allow_nan=False))
    golden = Path(__file__).resolve().parents[1]/"tests"/"golden.txt"
    assert result["lab"] == dict(s.split() for s in golden.read_text().splitlines() if s.strip())["bezel"]
    assert solved == accepted and result["solutions"] == [3,9,12]
    assert max(errors.values()) < 1e-13
    assert max(maxima["dials"].values()) < 1e-8
    assert max(maxima["limits"].values()) < 1e-8
    assert len(rings) == 5*320 and contacts == 1206
    assert max(ring_errors.values()) < 1e-7


if __name__ == "__main__":
    main(sys.stdin)
