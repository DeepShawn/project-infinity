"""Validate the 4D gates against the audio worklet, not just the plotted table."""
import hashlib
import json
from pathlib import Path
import struct
import sys

if __package__:
    from .aural import RATE, check, near, verify_tracks, verify
    from .sonar import events
    from .hydrophones import verify_coast
else:
    from aural import RATE, check, near, verify_tracks, verify
    from sonar import events
    from hydrophones import verify_coast

ORDER = ["twins-a", "twins-b", "apart-a", "apart-b", "incoming", "answer"]


def verify_packet(packet, times):
    check(len(packet) == 68 and packet[:4] == bytes((2, 10, 9, 6)), "Wrong strike")
    near(struct.unpack_from("<f", packet, 4)[0], 0.88, "pitch")
    check(len(times) == 8 and times[:6] == [0]*6 and all(v > 0 for v in times[6:]), "Inactive channel")
    active = []
    for i, (seconds, pan, gain) in enumerate(struct.iter_unpack("<fff", packet[8:])):
        if i >= 2:
            check((seconds, pan, gain) == (0, 0, 0), "Extra receiver")
            continue
        p = (-0.8, 0.8)[i]
        near(pan, p, "pan")
        near(gain, 0.425, "gain")
        near(seconds, times[i+6]*20/4000, "arrival")
        center = times[i+6]*RATE//200
        lag = round(RATE*0.18*abs(p)/343)
        active.append((center + lag*(p > 0), center + lag*(p < 0)))
    return list(map(min, zip(*active)))


def inspect(root):
    # Also check the three original tracks. Never silently skip an older
    # scenario after adding new routes.
    base = verify(root)
    data = json.loads((root/"capture.json").read_bytes())
    coast = verify_coast(root, data["coast"])
    array = data["array"]
    found = array["found"]
    check(found["hunt"]["verdict"] == found["hunt"]["attempts"] == 1, "Wrong solution")
    records = array["readings"]
    check([r["name"] for r in records] == ORDER, "Incomplete audition")
    index = {r["name"]: r for r in records}
    onsets = {}
    for k, rec in enumerate(records):
        name = rec["name"]
        view = rec["view"]
        row = k % 2
        turned = k >= 2
        check(view["turn"] is turned and view["mask"] == 192 and view["stage"] == 2, "Wrong setup")
        check(rec["row"] == view["playing"] == row and rec["rate"] == RATE, "Wrong row")
        check(rec["frames"] == 2*RATE, "Wrong clip length")
        if k < 4:
            sites = view["sites"]
            check(sites == records[0]["view"]["sites"], "Moved source during rotation")
            check(sites[0][:3] == sites[1][:3] and {p[3] for p in sites} == {-1, 1}, "Not W mirrors")
            pos = sites[row]
        else:
            check(len(view["sites"]) == 1 and view["hunt"]["verdict"] == -1, "Unexpected extra site")
            pos = found["sites"][0]
        check(len(pos) == 4 and all(x in (-1, 0, 1) for x in pos), "Bad coordinates")
        rows, _ = events(2, turned, [pos])
        expected = [0]*6 + list(rows[0][6:])
        check(view["time"][row] == expected, "Displayed times " + name)
        packet = (root/(name+".bin")).read_bytes()
        check(hashlib.sha256(packet).hexdigest() == rec["packet"], "Packet digest")
        onsets[name] = verify_packet(packet, expected)
        check(onsets[name] == rec["onset"], "Measured onset " + name)
    for j in [0, 2, 4]:
        for attr in ["packet", "float32", "onset"]:
            equal = records[j][attr] == records[j+1][attr]
            check(equal == (j != 2), "Incorrect comparison " + attr)
    pcm = verify_tracks(root, [array["track"]], {"array.wav": ORDER}, index, onsets)
    for j in (0, 2, 4):
        check((pcm[ORDER[j]] == pcm[ORDER[j+1]]) == (j != 2), "WAV comparison " + ORDER[j])
    return dict(source=found["sites"][0], mirror=records[0]["view"]["sites"],
                coast=coast, onsets=onsets, pcm=pcm, build=base["build"], worklet=base["audio"])


if __name__ == "__main__":
    print(json.dumps(inspect(Path(sys.argv[1])), ensure_ascii=False, indent=2))
