"""Follow labelled particles starting with the delivered file itself.
Every direction is an individual link. A six-particle jam stays stationary
during collision, even though its total momentum is zero.
"""
import base64
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from postmark_check import unpack

W, PAGE = 48, 48 * 44
D = ((2, 0), (1, 1), (-1, 1), (-2, 0), (-1, -1), (1, -1))


def require(ok, message):
    if not ok:
        raise ValueError("picture: " + message)


def read(code, site, side):
    require(len(code) <= 768, "code length")
    record = base64.b64decode(code+b'=' * (-len(code) % 4), altchars=b'-_', validate=True)
    require(base64.urlsafe_b64encode(record).rstrip(b'=') == code, "not canonical")
    blocks = unpack(record, header="∞W".encode()+b'\x01')
    require(set(blocks) == {b'INK2'}, "wrong payload")
    bitmap = blocks[b'INK2']
    require(len(bitmap) == 531 and bitmap[:3] == bytes((1, site, side)), "address")
    links = {}
    many = 0
    for i in range(PAGE):
        row, column = divmod(i, W)
        mask = (bitmap[3+i//4] >> (i%4*2)) & 3
        if not mask:
            continue
        many += mask == 3
        angle = (7*row + 3*column + column//3) % 4
        gold = [(0, 2, 4), (1, 3, 5), (0, 1, 2), (1, 2, 3)][angle]
        for d in range(6):
            blue = d not in gold
            if (mask >> int(blue)) & 1:
                links[6*i+d] = blue
    require(False in links.values(), "missing original drawing")
    return links, many


def rotation(angles):
    if len(angles) in (0, 1, 5, 6):
        return False
    return all(sum(D[k][axis] for k in angles) == 0 for axis in (0, 1))


TURNS = [rotation([d for d in range(6) if v >> d & 1]) for v in range(64)]


class Correspondence:
    def __init__(self, code, site, side):
        self.original, overlap = read(code, site, side)
        self.blue = sum(self.original.values())
        self.gold = len(self.original) - self.blue
        require(self.blue > 0 and overlap, "no shared stroke")
        self.overlap = overlap
        self.letters = self.original.copy()
        self.tick = 0
        self.a = [0]*8
        self.b = [0]*8
        self.mixed = 0
        self.exchanges = 0
        self.wrong_colour = 0
        self.length = len(code)

    def collide(self, reverse):
        by_site = {}
        for at, c in self.letters.items():
            i, d = divmod(at, 6)
            by_site[i] = by_site.get(i, 0) | (1 << d) | (128 if c else 64)
        self.mixed += sum(b >= 192 for b in by_site.values())
        turns = {i: -1 if (i+self.tick+reverse) % 2 else 1
                 for i, b in by_site.items() if TURNS[b & 63]}
        self.exchanges += sum(by_site[i] >= 192 for i in turns)
        result = {}
        for at, c in self.letters.items():
            i, d = divmod(at, 6)
            result[6*i+(d+turns.get(i, 0)) % 6] = c
        return result

    def forward(self, ports, reading):
        f, _, cross = ports
        moved = self.collide(False)
        if reading:
            for slot in moved.keys() & cross.keys():
                left, right = cross[slot]
                self.a[left] += 1
                self.b[right] += 1
        self.letters = {f[k]: v for k, v in moved.items()}
        self.tick += 1

    def backward(self, ports):
        _, undo, _ = ports
        self.letters = {undo[k]: v for k, v in self.letters.items()}
        self.tick -= 1
        self.letters = self.collide(True)

    def measure(self, cells, dye):
        all_ink, second = bytearray(b'!'*(PAGE*2)), bytearray(b'!'*(PAGE*2))
        hit = swapped = 0
        for at, c in self.letters.items():
            i, d = divmod(at, 6)
            all_ink[i] += 1 << d
            if c:
                second[i] += 1 << d
            old = self.original.get(at)
            hit += old == c
            swapped += old is not None and old != c
        self.wrong_colour += swapped
        require(len(self.letters) == self.gold+self.blue, "particle lost")
        require(all_ink == cells, "velocity")
        require(second == dye, "dye")
        return hit

    def report(self):
        require(self.mixed and self.exchanges and self.wrong_colour, "no interleaving")
        require(self.original == self.letters, "colour changed")
        return dict(gold=self.gold, blue=self.blue, overlap=self.overlap,
                    mixed_visits=self.mixed, mixed_turns=self.exchanges,
                    different_ink_in_matching_slot=self.wrong_colour, code=self.length)
