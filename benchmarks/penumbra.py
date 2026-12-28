"""Independent radial integral in 65-digit arithmetic. Requires mpmath 1.3.

cargo run --locked -p inf-physics --example penumbra | python3 benchmarks/penumbra.py
"""
import csv
import json
import sys
from collections import Counter

from mpmath import mp

mp.dps = 65
TWO_THIRDS = mp.mpf(2) / 3
LIMIT = mp.mpf(4) / 27


def cone(u):
    sine = mp.sqrt(1 - u) * u / mp.sqrt(LIMIT)
    return mp.asin(sine) if u <= TWO_THIRDS else mp.pi - mp.asin(sine)


def radial(u, angle):
    """Integrate du / sqrt(q - u^2 + u^3); q = 1/b^2, u = horizon/r."""
    q = u*u * (1-u) / mp.sin(angle)**2
    inward = angle < mp.pi / 2
    if q > LIMIT:
        # Cross the minimum of the cubic without sampling a singular peak.
        scale = mp.sqrt(q - LIMIT)
        finish = 1 if inward else 0
        a = mp.asinh((min(u,finish) - TWO_THIRDS) / scale)
        b = mp.asinh((max(u,finish) - TWO_THIRDS) / scale)

        def integrand(t):
            s = mp.sinh(t)
            return mp.cosh(t)/mp.sqrt(1 + s*s*(1 + scale*s))

        value = mp.quad(integrand,[a,0,b] if a < 0 < b else [a,b])
        return ("horizon" if inward else "infinity"), value

    # Three distinct real roots. Map the turning point to t=0 using
    # |u-turn|=(upper-lower)*sinh(t)^2. The square root cancels exactly.
    theta = mp.acos(1 - 27*q/2)/3
    neg, lower, upper = sorted((1+2*mp.cos(theta + k*TWO_THIRDS*mp.pi))/3
                               for k in range(3))
    inside = u > TWO_THIRDS
    turn = upper if inside else lower
    gap = upper-lower

    def leg(x):
        bound = mp.asinh(mp.sqrt(abs(x-turn)/gap))
        return mp.quad(lambda t: 2 / mp.sqrt(turn-neg +
                       (gap if inside else -gap)*mp.sinh(t)**2), [0,bound])

    return (("horizon" if inside else "infinity"),
            leg(int(inside)) + (1 if inside != inward else -1)*leg(u))


def check(stream):
    # Convert via binary64 to integrate the actual representable inputs.
    error = Counter()
    counts = Counter()
    mismatches = []
    for row in csv.DictReader(stream):
        r, rim, a, phi = (mp.mpf(float(row[k])) for k in ("radius","rim","angle","phi"))
        relative = mp.mpf(float(row["phi_relative"]))
        u = 1/r
        exact = cone(u)
        delta = a - rim
        assert delta
        physical, raw = radial(u,a)
        # Also isolate propagation error from conditioning of the
        # displayed binary64 angle. The second integral holds its signed
        # displacement from the cone fixed at the representable offset.
        fixed, ref = radial(u,exact+delta)
        counts[row["end"]] += 1
        if fixed != row["end"] or physical != row["end"]:
            mismatches.append(row)
        for key, x in [
            ("cone",rim-exact),
            ("arc_from_binary64_angle",phi-raw),
            ("arc_at_fixed_offset",relative-ref),
            ("encoding_difference",raw-ref),
        ]:
            error[key] = max(error[key],float(abs(x)))
        if abs(delta) >= mp.mpf("1e-7"):
            error["arc_above_1e-7"] = max(error["arc_above_1e-7"],float(abs(phi-raw)))
    out = {"rays":dict(counts),"max_error_radians":dict(error),"mismatches":mismatches}
    print(json.dumps(out,indent=2,allow_nan=False))
    assert counts == {"horizon":40,"infinity":40}
    assert not mismatches
    assert error["arc_from_binary64_angle"] < 1e-7
    assert error["arc_at_fixed_offset"] < 1e-7
    assert error["arc_above_1e-7"] < 1e-7


if __name__ == "__main__":
    check(sys.stdin)
