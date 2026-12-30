"""Compare the observed star to a separate fixed-step RK4 integration in XZ.

Inputs are the three-body figure eight in AU, solar masses and years.
No integrator, state reader or fitted force values are shared with Rust.
"""
from math import dist, hypot, isfinite, tau
import json
import sys

TICK = 0.28 / 30
DIAMETER = 2 * 7 * 0.00465
POWERS = (-295, -294, 0, 100, 263, 264, 300)


def initial(power):
    x, z = -0.97000436, 0.24308753
    u, v = -0.93240737 * tau, -0.86473146 * tau
    r = hypot(x, z)
    kick = power / 10000 * tau / (2 * r ** 1.5)
    return [x, z, -x, -z, 0., 0., -u/2+x*kick, -v/2+z*kick,
            -u/2-x*kick, -v/2-z*kick, u, v]


def derivative(y):
    d = y[6:] + [0.] * 6
    for i, j in [(0, 2), (2, 4), (4, 0)]:
        x, z = y[j] - y[i], y[j+1] - y[i+1]
        pull = tau**2 / (x*x + z*z) ** 1.5
        d[i+6] += x * pull
        d[i+7] += z * pull
        d[j+6] -= x * pull
        d[j+7] -= z * pull
    return d


def orbit(power, split):
    y = initial(power)
    h = TICK / split
    path = [y[4:6]]
    for _ in range(360):
        for _ in range(split):
            a = derivative(y)
            b = derivative([q + h/2 * v for q, v in zip(y, a)])
            c = derivative([q + h/2 * v for q, v in zip(y, b)])
            d = derivative([q + h * v for q, v in zip(y, c)])
            y = [q+h/6*(i+2*j+2*k+l) for q, i, j, k, l in zip(y,a,b,c,d)]
        path.append(y[4:6])
    return path


def first(samples):
    return next((k for k, d in enumerate(samples) if d>=1.), None)


def check(source):
    rows = {i: [] for i in POWERS}
    for s in source:
        power, index, *data = s.split()
        values = [float(q) for q in data]
        assert len(values)==6 and all(map(isfinite,values))
        target = rows[int(power)]
        assert int(index) == len(target) < 361
        assert abs(values[0]-int(index)*TICK) < 1e-12
        assert abs(dist(values[1:3],values[3:5])/DIAMETER - values[5]) < 1e-11
        target.append(values)
    assert all(len(v)==361 for v in rows.values())
    reference = orbit(0,32)
    output = []
    for power in POWERS:
        trace = rows[power]
        other = orbit(power,32)
        coarse = orbit(power,16)
        error = max(dist(p,q) for p,q in zip(other,coarse))
        assert error<1e-7, error
        gap = [dist(a,b)/DIAMETER for a,b in zip(reference,other)]
        apart = [s[-1] for s in trace]
        positions = max(max(dist(a,s[1:3]),dist(b,s[3:5])) for a,b,s in zip(reference,other,trace))
        difference = max(abs(a-b) for a,b in zip(gap,apart))
        # The diameter is 0.0651 AU. Two independent position errors of
        # 5e-7 AU each can contribute at most 1.54e-5 diameters in total.
        # Check the discrete first crossing as well as pointwise error.
        assert positions < 5e-7 and difference < 1.6e-5, (power, positions, difference)
        assert first(gap) == first(apart), power
        assert all((d >= 1.) == (a >= 1.) for d,a in zip(gap,apart)), power
        spring = dict(basis_points=power,first=first(apart),rk_first=first(gap),
                      peak=round(max(apart),8),rk_peak=round(max(gap),8),
                      max_delta_au=round(positions,10),max_delta_diameters=round(difference,10),
                      refinement_au=round(error,11))
        output.append(spring)
    return output


if __name__ == "__main__":
    print(json.dumps(check(sys.stdin),indent=2))
