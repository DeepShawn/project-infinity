"""Recompute receiver geometry, voice gains, packet delays and stereo PCM onsets."""
import hashlib
import json
import math
from pathlib import Path
import struct
import sys
import wave

RATE = 48000
# Figure in the listener's metres, local metres, number of open seams.
SHORT = [(0, 0, 0), (6, 8, 1), (12, 8, 1), (9, 16, 2), (36, 16, 2)]
LONG = [(0, 0, 0), (48, 22, 2), (12, 22, 2), (15, 44, 4), (240, 44, 4)]
# Index of active row (0 = all), yaw, local corridor, playback stretch.
EVENTS = {
    "front": (2, 0, SHORT, 1), "left-ear": (2, 90, SHORT, 1),
    "back-to-front": (2, 0, SHORT, 1), "right-ear": (2, -90, SHORT, 1),
    "centre": (2, 0, SHORT, 1), "behind": (3, 0, SHORT, 1),
    "short": (0, 0, SHORT, 1), "short-slow": (0, 0, SHORT, 24),
    "disconnected": (0, 0, SHORT[:1], 1), "long-slow": (0, 0, LONG, 1.45 * 343 / 44),
}
TRACKS = {"stereo.wav": ["left-ear", "front", "right-ear"],
          "gates.wav": ["short-slow", "disconnected", "long-slow"],
          "range.wav": ["front", "behind"]}


def check(passed, message):
    if not passed:
        raise ValueError(message)


def near(actual, target, label):
    check(type(actual) in (float, int) and math.isclose(actual, target, abs_tol=1e-8, rel_tol=3e-7),
          f"{label} expected {target:.9g}, got {actual}")


def verify_strike(data, command):
    name = data["name"]
    solo, yaw, path, stretch = EVENTS[name]
    a = data["ear"]
    check(data["rate"] == RATE and a["solo"] == solo and a["yaw"] == yaw
          and a["mark"] == 0 and not a["guide"], "Wrong receiver " + name)
    check(len(command) == 68 and command[:4] == bytes((2, 10, 9, 6)), "Strike packet " + name)
    near(struct.unpack_from("<f", command, 4)[0], 0.76, "pitch")
    near(a["stretch"], stretch, "stretch")
    check(all(len(a[key]) == len(path) for key in ("length", "image", "time", "hops", "pan")), "Missing paths")
    gain = [0.74**doors / (1 + (image / 5)**2) for image, _, doors in path]
    active = []
    for i, (sec, pan, amp) in enumerate(struct.iter_unpack("<fff", command[8:])):
        if i >= len(path):
            check((sec, pan, amp) == (0, 0, 0), "Orphan voice")
            continue
        image, length, hops = path[i]
        balance = yaw / 90 * (1 if i % 2 == 0 else -1) if i else 0
        for key, goal in [("image", image), ("length", length), ("hops", hops),
                          ("time", length / 343), ("pan", balance)]:
            near(a[key][i], goal, key)
        near(sec, length * stretch / 343, "arrival")
        near(pan, balance, "pan")
        expected = 1.2 * gain[i] / max(1, sum(gain)) if solo in (0, i + 1) else 0
        near(amp, expected, "gain")
        if not expected:
            check(amp == 0, "Muted route still has gain")
            continue
        t = round(RATE * length * stretch / 343)
        gap = round(RATE * 0.18 * abs(balance) / 343)
        active.append([t + gap * (balance > 0), t + gap * (balance < 0)])
    onset = list(map(min, zip(*active)))
    check(onset == data["onset"] and len(onset) == 2, "Arrival mismatch " + name)
    return onset


def verify(root):
    data = json.loads((root / "capture.json").read_text())
    check(data["complete"] and data["cached"] and data["errors"] == [], "Not a clean offline run")
    check([e["name"] for e in data["events"]] == list(EVENTS), "Unfinished session")
    events = {e["name"]: e for e in data["events"]}
    check(len({(e["instant"], e["world"]) for e in data["events"][:8]}) == 1, "The meter advanced time")
    check([e["instant"] - events["front"]["instant"] for e in data["events"][-2:]] == [1, 2], "Splice count")
    onsets = {}
    for name, e in events.items():
        cmd = (root / (name + ".bin")).read_bytes()
        check(hashlib.sha256(cmd).hexdigest() == e["packet"], "Packet digest")
        onsets[name] = verify_strike(e, cmd)
    verify_tracks(root, data["tracks"], TRACKS, events, onsets)
    return dict(build=data["build"], audio=data["worklet"], events=onsets, tracks=len(TRACKS))


def verify_tracks(root, tracks, orders, events, onsets):
    check([v["file"] for v in tracks] == list(orders), "Missing track")
    digests = {}
    for track in tracks:
        name = track["file"]
        check(track["order"] == orders[name], "Track order")
        src = root / name
        check(hashlib.sha256(src.read_bytes()).hexdigest() == track["sha256"], "WAV digest")
        with wave.open(str(src)) as audio:
            count = sum(events[n]["frames"] for n in track["order"])
            check(track["sampleRate"] == RATE and 0 < track["adjust"] < math.inf, "Track gain or rate")
            near(track["seconds"], count / RATE, "Track duration")
            check((audio.getnchannels(), audio.getsampwidth(), audio.getframerate(), audio.getnframes())
                  == (2, 2, RATE, count), "PCM format")
            for event in track["order"]:
                entry = events[event]
                samples = audio.readframes(entry["frames"])
                check(len(samples) == 4 * entry["frames"], "Truncated PCM " + event)
                digests[event] = hashlib.sha256(samples).hexdigest()
                onset, peak = [-1, -1], [0, 0]
                for i, (v,) in enumerate(struct.iter_unpack("<h", samples)):
                    ch = i % 2
                    if v and onset[ch] < 0:
                        onset[ch] = i // 2
                    peak[ch] = max(peak[ch], abs(v))
                check(onset == onsets[event], "PCM time difference " + event)
                for actual, raw in zip(peak, entry["peak"], strict=True):
                    check(0 < actual < 32767 and abs(raw * track["adjust"] * 32767 - actual) <= 0.51,
                          "Changed volume " + event)
    return digests


if __name__ == "__main__":
    print(json.dumps(verify(Path(sys.argv[1])), indent=2, ensure_ascii=False))
