"""Independent verifier for both sides of a DUET letter.

Read the game's real file or URL code. Recreate the maze from both pens,
then compute legal destinations and ones from which both lights are still
reachable. The engine sends no wall mask or success flag inside a letter.
"""
import base64
import hashlib
import json
from pathlib import Path
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from benchmarks.inkshadow import choose, need, reverse_layers, street
from tools.postmark_check import unpack

SIZE = 531
MAX = 640


def decode(code):
    need(0 < len(code) < 860, "code length")
    buf = base64.b64decode(code + "=" * (-len(code) % 4), altchars=b"-_", validate=True)
    need(base64.urlsafe_b64encode(buf).decode().rstrip("=") == code, "code format")
    return buf


def envelope(body):
    need(len(body) <= MAX, "file length")
    chunks = unpack(body, header="∞W".encode() + bytes([1]))
    need(set(chunks) == {b"DUET"}, "chunk")
    raw = chunks[b"DUET"]
    need(len(raw) >= SIZE and raw[0] == 1, "format")
    total, count = raw[1:3]
    need(0 < total <= 32 and count <= 32 and len(raw) == SIZE + total + count, "route sizes")
    ink = raw[3:SIZE]
    need(any(b & 0x55 for b in ink) and any(b & 0xaa for b in ink), "both pens")
    red = [0, *raw[SIZE:SIZE+total]]
    white = [0, *raw[SIZE+total:]]
    return ink, red, white


def validate(data):
    ink, red, white = envelope(data)
    roads, ports, _ = street(bytes([1, 0, 0]) + ink)
    need(red[-1] == 15 and 15 not in red[:-1], "first exit")
    need(all(b in roads[a] for a, b in zip(red, red[1:])), "illegal landing")
    _, contacts = choose(roads, ports, red)
    if len(white) > 1:
        need(len(white) == contacts[-1][0]+1, "reply length")
        need(all(0 <= b < 32 and (a == b or b in roads[a]) for a, b in zip(white, white[1:])),
             "illegal move")
        need(all(white[t] == cell == red[t] ^ 16 for t, cell in contacts), "incomplete reply")
    return dict(red=red, white=white, contacts=contacts, ink=hashlib.sha256(ink).hexdigest())


def bitset(tiles):
    return sum(1 << i for i in tiles)


def check(raw, turns, puzzle, answer, masks):
    challenge, reply = validate(puzzle), validate(answer)
    ink, red, white = envelope(answer)
    need(challenge == dict(reply, white=[0]) and len(white) > 1, "unrelated envelopes")
    need(ink == raw[3:], "ink changed")
    roads, _, path = street(raw)
    kept = min(turns, (33-len(path)) // 2)
    need(red == [0, *([path[1], 0] * kept), *path[1:]], "different red trail")
    stages = reverse_layers(roads, reply["contacts"])
    need(len(masks) == len(white)-1, "branch count")
    choices = forks = 0
    for i, (tile, row) in enumerate(zip(white[:-1], masks, strict=True)):
        legal = {tile} | roads[tile]
        good = legal & stages[i+1]
        need(row == [bitset(legal), bitset(good)], f"takeover at {i}")
        need(white[i+1] in good, "unreachable")
        choices += len(good)
        forks += len(good) > 1
    return reply, choices, forks


def report(lines):
    cases = receipts = positions = choices = forks = biggest = 0
    example = {}
    for line in lines:
        idx, data, turns, q, r, states = line.split(" ", 5)
        need((int(idx), int(turns)) == (cases // 3, [0, 1, 41][cases % 3]), "input order")
        ask, reply = decode(q), decode(r)
        record, viable, splits = check(bytes.fromhex(data), int(turns), ask, reply, json.loads(states))
        positions += len(record["white"]) - 1
        biggest = max(biggest, len(ask), len(reply))
        choices += viable
        forks += splits
        if (idx, turns) == ("385", "0"):
            example = dict(record, puzzleCode=q, replyCode=r)
        cases += 1
        receipts += 2
    need(cases == 386*3, "missing routes")
    return dict(letters=receipts, cases=cases, positions=positions, attempts=positions*32,
                viable=choices, forks=forks, largestFile=biggest, example=example)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        print(json.dumps(report(sys.stdin), indent=2))
    else:
        for name in sys.argv[1:]:
            with Path(name).open("rb") as file:
                print(json.dumps(validate(file.read(MAX+1)), indent=2))
