"""Inverse audit using a permutation of directed links and integer momenta.

Rust streams a six-bit word per site. Here each particle uses its own link.
No Rust trace, wall mask or measured flux is fed into later predictions.
"""
import json
import math
import sys

W, H, T, N = 48, 44, 120, 8
PAGE = W * H
SITES = 2 * PAGE
# x is doubled so adjacent rows are staggered by one integer.
D = ((2, 0), (1, 1), (-1, 1), (-2, 0), (-1, -1), (1, -1))


def require(ok, why):
    if not ok:
        raise ValueError(why)


def collide(bits, turn):
    directions = [k for k in range(6) if (bits >> k) & 1]
    zero = all(sum(D[d][a] for d in directions) == 0 for a in (0, 1))
    return [(d + (turn if zero else 0)) % 6 for d in directions]


TABLE = {(p, b): collide(b, 1 if p == 0 else -1) for p in range(2) for b in range(64)}


def permutation(blocked, mark):
    require(0 <= mark < N and all(PAGE <= i < SITES for i in blocked), "undefined wall or gate")
    f, b, samples = {}, {}, {}
    for i in range(SITES):
        if i in blocked:
            continue
        y, x = divmod(i, W)
        u = 2 * x + y % 2
        for k, (dx, dy) in enumerate(D):
            row = y + dy
            col = (u + dx) // 2
            shift = (int(row >= H) - int(y >= H)) * (W // N) * mark
            dest = row * W + (col + shift) % W
            at = 6*i+k
            if dest in blocked or not 0 <= dest < SITES:
                out = 6*i+(k+3) % 6
            else:
                out = 6*dest+k
                if y < H <= row:
                    samples[at] = col % W // (W // N), dest % W // (W // N)
            require(out not in b, "two particles can enter the same slot")
            f[at], b[out] = out, at
    require(f.keys() == b.keys(), "missing inverse")
    return f, b, samples


def raster(plots):
    # Test cell centres by inverting the footprint basis. This avoids
    # assuming the input basis has exactly unit length.
    result = set()
    for x, z, ax, az, bx, bz, hx, hz in plots:
        det = ax*bz - az*bx
        require(abs(det-1) < 1e-10 and 0 < hx < 12 and 0 < hz < 12, "bad house")
        for j in range(2, H-2):
            v = (j-(H-1)/2) * 1.25 * math.sqrt(3) - z
            if abs(v) > math.hypot(hx, hz):
                continue
            for i in range(W):
                u = (i-(W-1)/2+(-0.25 if j % 2 == 0 else 0.25))*2.5-x
                if abs((u*bz-v*bx)/det) <= hx and abs((ax*v-az*u)/det) <= hz:
                    result.add(PAGE+j*W+i)
    return result


class Model:
    def __init__(self, start):
        self.state = {i: v for i, v in enumerate(start) if v}
        self.tick = 0
        self.a, self.b = [0]*N, [0]*N

    def scatter(self, backward=False):
        def rotated(site, word):
            parity = (site+self.tick+int(backward)) % 2
            for d in TABLE[parity, word]:
                yield 6*site+d

        return (j for i, v in self.state.items() for j in rotated(i, v))

    def gather(self, particles):
        self.state = {}
        for link in particles:
            site, k = divmod(link, 6)
            self.state[site] = self.state.get(site, 0) + 2**k

    def forward(self, wires, count):
        f, _, samples = wires
        links = []
        for at in self.scatter():
            if count and at in samples:
                u, v = samples[at]
                self.a[u] += 1
                self.b[v] += 1
            links.append(f[at])
        self.gather(links)
        self.tick += 1

    def backward(self, wires):
        _, b, _ = wires
        links = [b[6*i+k] for i, word in self.state.items() for k in range(6) if (word >> k) & 1]
        self.gather(links)
        self.tick -= 1
        self.gather(list(self.scatter(True)))


def cities(lines, reply=False):
    if reply:
        if __package__:
            from .correspondence import Correspondence
        else:
            from correspondence import Correspondence
    rows = iter(lines)

    def get(tag, count):
        item = next(rows).rstrip(b'\r\n').split(b' ')
        require(len(item) == count+1 and item[0] == tag, f"missing {tag!r}")
        return item[1:]

    report = []
    for serial in range(6):
        k, n, name, year, homes, seed, count, width, turn = get(b'C', 9)
        require((int(k), int(n)) == divmod(serial, 2) and (int(width), int(turn)) == (W, T), "case")
        plots = [tuple(map(float, get(b'B', 8))) for _ in range(int(count))]
        blocked = raster(plots)
        mask, = get(b'M', 1)
        require(len(mask) == PAGE and set(mask) <= set(b'01') and blocked, "empty geometry")
        require(blocked == {PAGE+i for i, bit in enumerate(mask) if bit == 49}, "town raster")
        true_mark = int(seed) % (N-1) + 1
        ports = {m: permutation(blocked, m) for m in [0, true_mark]}
        if reply:
            message, = get(b'P', 1)
            model = Correspondence(message, int(k), int(n))
        t, good, total, first, *paint = get(b'T', 4+reply)
        start = [v-33 for v in first]
        mass = sum(v.bit_count() for v in start)
        require(int(t) == 0 and len(start) == SITES and all(0 <= v < 64 for v in start)
                and int(good) == mass == int(total) and mass > 0 and not any(start[PAGE:]), "paper")
        if reply:
            require(model.measure(first, paint[0]) == mass, "incorrect opening")
        else:
            model = Model(start)
        results = []
        through = 0
        for leg, (stage, aperture) in enumerate([(b'Outward', true_mark), (b'Return', 0),
                                                 (b'Retry', 0), (b'Return', true_mark)]):
            label, selected = get(b'A', 2)
            require(label == stage and int(selected) == (aperture if leg else 0), "lock state")
            for _ in range(T):
                if stage == b'Return':
                    model.backward(ports[aperture])
                else:
                    model.forward(ports[aperture], leg == 0)
                tick, held, amount, cells, *paint = get(b'T', 4+reply)
                require(int(tick) == model.tick and int(amount) == mass, "time or mass")
                if reply:
                    hit = model.measure(cells, paint[0])
                    require(int(held) == hit, "colour-sensitive counter")
                else:
                    values = bytearray(b'!'*SITES)
                    count_here, hit = 0, 0
                    for i, bits in model.state.items():
                        values[i] += bits
                        hit += (bits & start[i]).bit_count()
                        count_here += bits.bit_count()
                    require(count_here == mass and int(held) == hit, "particle count or overlap")
                    require(cells == values, f"velocity mismatch in city {serial} leg {leg} tick {model.tick}")
            totals = list(map(int, get(b'F', 16)))
            require(totals == model.a + model.b, "gate meters")
            if leg == 0:
                through = sum(model.a)
                matches = [j for j in range(N) if model.b[j:]+model.b[:j] == model.a]
                require(through > 0 and matches == [true_mark], "ambiguous signature")
            results.append(hit)
        require(results[0] == results[2] and results[1] < mass and results[3] == mass, "recovery")
        report.append(dict(city=name.decode(), years=int(year), homes=int(homes), walls=len(blocked),
                           particles=mass, gate=true_mark, crossings=through,
                           north=model.a, south=model.b, lost=mass-results[1], restored=results[3]))
        if reply:
            report[-1].update(model.report())
    require(next(rows, None) is None, "spare trace")
    return dict(frames=6*(4*T+1), slots_per_frame=SITES*6, towns=report)


if __name__ == '__main__':
    require(sys.argv[1:] in ([], ["--reply"]), "unknown argument")
    print(json.dumps(cities(sys.stdin.buffer, bool(sys.argv[1:])), ensure_ascii=False, indent=2))
