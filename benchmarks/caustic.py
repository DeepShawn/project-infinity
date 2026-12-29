"""Independently recover all binary lens images from one real coefficient.

The game uses a complex quintic in image position. Here we eliminate the
position instead. For each separation and integer source, all coefficients
below are exact integers up to the final conversion of isolated roots.
"""
from decimal import Decimal as D, localcontext
import argparse
import csv
import json
import math

SCALE = 4000
DIST = (2480, 4000, 6400, 9120)
HEADER = "span,x,y,order,u,v,gain,delay".split(",")


def add(*terms):
    out = [0] * max(map(len, terms))
    for p in terms:
        for i, x in enumerate(p):
            out[i] += x
    while len(out) > 1 and out[-1] == 0:
        out.pop()
    return out


def mul(*terms):
    acc = [1]
    for p in terms:
        out = [0] * (len(acc) + len(p) - 1)
        for i, x in enumerate(acc):
            for j, y in enumerate(p):
                out[i+j] += x*y
        acc = out
    return acc


def polynomial(d, u, v):
    # S = units per radian on the reduced angle scale. Coordinates relative
    # to the primary. B = 0.2 / r_secondary^2 and T = 1 - A - B.
    q = [u, -d]
    f = add(mul(q, q), [v*v])
    g = [-SCALE**2, 5*d*d]
    e = add(mul(g, [1, -1]), [0, 4*SCALE**2])
    h = add(mul(g, f), mul([0, 8*d*SCALE**2], q))
    w = add(f, mul([-2*d], q, [1, -1]))
    return add(mul(f, e, e), mul([0, 5], h, w))


def positive(p):
    """All positive simple roots by Descartes subdivision on 0 < B/(1+B) < 1."""
    n = len(p)-1
    assert n > 0 and p[0] and p[-1]
    # Homogenize to Bernstein form. Sign changes give an upper bound
    # differing from the number of roots by an even integer.
    weights = [p[i]*math.factorial(i)*math.factorial(n-i) for i in range(n+1)]
    queue = [(weights, 0, 1)]
    while queue:
        row, lo, den = queue.pop()
        signs = [x > 0 for x in row if x]
        count = sum(a != b for a, b in zip(signs, signs[1:]))
        if count == 0:
            continue
        if count == 1 and row[0] and row[-1]:
            first = row[0] > 0
            for _ in range(92):
                lo *= 2
                den *= 2
                a, b = lo+1, den-lo-1
                scale = 1
                value = p[-1]
                for x in p[-2::-1]:
                    scale *= b
                    value = value*a + x*scale
                if not value:
                    yield D(a)/b
                    break
                if (value > 0) == first:
                    lo += 1
            else:
                yield D(2*lo+1)/(2*den-2*lo-1)
            continue
        assert den.bit_length() < 80, "unresolved multiple root"
        left, right = [], []
        for i in range(n+1):
            left.append(row[0] << (n-i))
            right.append(row[-1] << (n-i))
            row = [a+b for a, b in zip(row, row[1:])]
        if not left[-1]:
            yield D(2*lo+1)/(2*den-2*lo-1)
        queue.append((right[::-1], 2*lo+1, 2*den))
        queue.append((left, 2*lo, 2*den))


def axis(d, u):
    # For y = 0 the real image coordinate obeys
    # x^3 - (u+d) x^2 + (ud-1) x + 0.8 d = 0. Its roots interlace the poles.
    h = (d+u)/3
    p = u*d-1-3*h*h
    q = (u*d-1-2*h*h)*h+0.8*d
    r = math.sqrt(-p/3)
    t = math.acos(-q/(2*r**3))/3
    for k in range(3):
        yield h+2*r*math.cos(t+k*math.tau/3), 0.
    # The other branch requires T=0. Use the intersection chord expressed
    # by the two radii and Heron's formula, including the internal tangency.
    if 0 < u < d:
        r1, r2 = math.sqrt(0.8*d/(d-u)), math.sqrt(0.2*d/u)
        if abs(r1-r2) < d < r1+r2:
            s = (d+r1+r2)/2
            y = 2*math.sqrt(s*(s-d)*(s-r1)*(s-r2))/d
            x = (d+(r1-r2)*(r1+r2)/d)/2
            yield x, -y
            yield x, y


def coordinates(span, x, y):
    step = DIST[span]
    i = x*125 + step//5
    j = y*125
    if not j:
        yield from axis(step/SCALE, i/SCALE)
        return
    d, u, v = D(step)/SCALE, D(i)/SCALE, D(j)/SCALE
    poly = polynomial(step, i, j)
    assert len(poly) == 6
    for b in positive(poly):
        q = u - d*b
        f = q*q + v*v
        g = d*d*b-D('0.2')
        den = D('1.6')*d*q*b + g*f
        num = f*(g*(1-b)+D('0.8')*b)
        assert den, (span, x, y, b, "dependent quadratics")
        t = num/den
        assert abs(D('0.8')*t*t + f*(t-(1-b))) < D('1e-16'), (span, x, y, b, t)
        assert abs(g*t*t-2*d*q*b*t+f*b) < D('1e-16')
        yield float(q/t), float(v/t)


def expose(span, x, y):
    d = DIST[span]/SCALE
    out = []
    with localcontext() as ctx:
        ctx.prec = 38
        for a, b in coordinates(span, x, y):
            off_x, off_y = a-0.2*d-x/32, b-y/32
            tau = (off_x*off_x + off_y*off_y)/2
            xx, yy, xy = 1., 1., 0.
            for r, weight in [(a, 0.8), (a-d, 0.2)]:
                radius = math.hypot(r, b)
                k = weight/radius**2
                off_x -= k*r
                off_y -= k*b
                tau -= weight*math.log(radius)
                xx += k*(2*(r/radius)**2-1)
                yy += k*(2*(b/radius)**2-1)
                xy += 2*k*r*b/radius**2
            if max(abs(off_x), abs(off_y)) > 1e-10:
                raise ValueError(("not stationary", span, x, y, a, b, off_x, off_y))
            out.append((tau, b, a-0.2*d, 1/(xx*yy-xy*xy)))
    out.sort()
    if len(out) not in (3, 5):
        raise ValueError(("missing images", span, x, y, out))
    return [(a, b, gain, t-out[0][0]) for t, b, a, gain in out]


def check(source):
    rows = csv.reader(source)
    if next(rows, None) != HEADER:
        raise ValueError("incomplete header")
    five = [0]*4
    high = dict.fromkeys(HEADER[4:], 0.)
    separation, peak, longest, signed = math.inf, 0., 0., 0.
    total = 0
    for span in range(4):
        for x in range(-32, 33):
            for y in range(-24, 25):
                target = expose(span, x, y)
                values = []
                for step, ref in enumerate(target):
                    fields = next(rows, [])
                    head = [str(i) for i in (span, x, y, step)]
                    if len(fields) != len(HEADER) or fields[:4] != head:
                        raise ValueError(("absent or unordered image", head))
                    got = list(map(float, fields[4:]))
                    for name, val, exact in zip(HEADER[4:], got, ref, strict=True):
                        err = abs(val-exact)
                        if not math.isfinite(val) or err >= (2e-8 if name == "gain" else 2e-10):
                            raise ValueError(("incorrect image", head, name, val, exact))
                        high[name] = max(high[name], err)
                    if got[-1] < 0 or (step == 0 and (got[-1] != 0 or got[2] <= 0)):
                        raise ValueError(("first light", head))
                    peak = max(peak, abs(got[2]))
                    longest = max(longest, got[3])
                    for previous in values:
                        separation = min(separation, math.dist(previous[:2], got[:2]))
                    values.append(got)
                    total += 1
                if len(values) == 5:
                    five[span] += 1
                    signed = max(signed, abs(sum(i[2] for i in values)-1))
    if next(rows, None) is not None or signed > 1e-7 or separation < 1e-5:
        raise ValueError("surplus data or broken invariant")
    return dict(settings=4*65*49, five=five, images=total, closest=separation, peak=peak,
                last=longest, maxError=high, signedResidual=signed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=argparse.FileType(), nargs="?", default="-")
    print(json.dumps(check(parser.parse_args().table), sort_keys=True))
