"""Independently predict each PCM word heard from the two hydrophones.

Propagate each source forward, align the recordings, recover the transmitted
integers, then calculate both resampled passes at device rate. No WAV, JS
callback or worklet result feeds the prediction.
"""
import hashlib
import math
import struct
import wave

if __package__:
    from .undertow import PAD, TICKS, templates, dot, unit, window, quantize, require
else:
    from undertow import PAD, TICKS, templates, dot, unit, window, quantize, require

ORDER = ["mono", "stereo-coast", "interference", "residual", "recovered", "minus-four", "minus-five"]
FRAMES = 24000
RATE = 48000


def align(raw, shift=0):
    return [raw[i + 2*(PAD + shift*(i % 2))] for i in range(2*TICKS)]


def command(pcm):
    # Vec count, cancel current audition, signed stereo block.
    require(len(pcm) == 288, "Channel count")
    out = bytearray((2, 10, 11))
    for v in pcm:
        require(-30000 <= v <= 30000, "Input range")
        n = 2*v if v >= 0 else -2*v-1
        while n >= 128:
            out.append((n & 127)+128)
            n //= 128
        out.append(n)
    return bytes(out)


def samples(pcm, gain):
    # A zero at each end fades discontinuities over one cell. The
    # monitor goes back over the same 144 pairs after a short gap.
    pairs = list(zip(pcm[::2], pcm[1::2], strict=True))
    source = [(0, 0)] + pairs + [(0, 0)]*192 + pairs[::-1] + [(0, 0)]
    for frame in range(FRAMES):
        left, phase = divmod(frame*1536, RATE)
        # Synth smooths its startup level once at each block of 128.
        time = min(FRAMES, (frame//128+1)*128) / RATE
        volume = .8 * (1-math.exp(-time/.05)) / 60000
        for channel in range(2):
            v = 0.
            if left+1 < len(source):
                a, b = source[left][channel], source[left+1][channel]
                v = (a + (b-a)*phase/RATE)*volume
            yield v, round(v*32767*gain)


def compare(pcm, rendered, gain):
    require(len(rendered) == FRAMES*4, "Truncated recording")
    maximum = 0
    onset = [-1, -1]
    peak = [0., 0.]
    for i, ((v, expected), (actual,)) in enumerate(zip(samples(pcm, gain), struct.iter_unpack("<h", rendered), strict=True)):
        channel = i % 2
        if v and onset[channel] == -1:
            onset[channel] = i//2
        peak[channel] = max(peak[channel], abs(v))
        maximum = max(maximum, abs(actual-expected))
    require(maximum <= 1, "Unexpected worklet waveform")
    return maximum, onset, peak


def predict(states):
    first = states["residual"]["duet"]["anchor"]
    second = states["residual"]["choice"]
    require(type(first) is type(second) is int and 0 <= first < 35 and 0 <= second < 35 and first != second, "Towers")
    bank = templates(0, 0)
    stereo = align(quantize(bank[7], 0))
    mono = [stereo[i-i%2] for i in range(len(stereo))]
    raw = quantize([x + .25*y for x, y in zip(bank[first], bank[second])], 0)
    mixed = align(raw)
    norm = unit(window(raw))
    bars = [dot(norm, unit(x)) for x in bank]
    require(bars.index(max(bars)) == first, "Not the peak")
    for key in ("interference", "recovered"):
        view = states[key]["duet"]
        require(view["anchor"] == -1 and view["round"] == 1 and not view["landed"]
                and all(abs(a-b) < 5e-10 for a,b in zip(view["bars"], bars, strict=True)), "Displayed correlation")
    reduced = align(quantize([v - bars[first]*x for v,x in zip(norm, unit(bank[first]))], 0))
    remain = 1.-bars[first]**2
    require(abs(states["residual"]["duet"]["energy"] - remain) < 5e-10 and states["residual"]["solved"],
            "Subtracted energy")
    far = quantize(templates(2, 3)[11], -5)
    require(not states["mono"]["stereo"] and states["mono"]["found"] == 2
            and states["stereo-coast"]["stereo"] and states["stereo-coast"]["found"] == 1
            and states["minus-four"]["shift"] == -4 and states["minus-four"]["found"] == 0
            and states["minus-five"]["shift"] == -5 and states["minus-five"]["found"] == 1, "Calibration")
    return [mono, stereo, mixed, reduced, mixed, align(far, -4), align(far, -5)]


def verify_coast(root, coast):
    records = coast["events"]
    track = coast["track"]
    require([e["name"] for e in records] == ORDER == track["order"] and track["file"] == "undertow.wav", "Tapes")
    gain = track["adjust"]
    require(0 < gain < 100 and track["sampleRate"] == RATE and track["seconds"] == len(ORDER)/2, "Playback")
    expected = predict({e["name"]:e["view"] for e in records})
    path = root/"undertow.wav"
    require(hashlib.sha256(path.read_bytes()).hexdigest() == track["sha256"], "WAV digest")
    errors, peaks = {}, []
    with wave.open(str(path), "rb") as stream:
        require(stream.getparams()[:4] == (2, 2, RATE, FRAMES*len(records)), "Audio format")
        for clip, values in zip(records, expected, strict=True):
            key = clip["name"]
            packet = (root/(key+".bin")).read_bytes()
            require(hashlib.sha256(packet).hexdigest() == clip["packet"] and packet == command(values), "PCM packet "+key)
            err, start, peak = compare(values, stream.readframes(FRAMES), gain)
            require(clip["onset"] == start and clip["frames"] == FRAMES and all(
                    abs(a-b) < 2e-6 for a,b in zip(clip["peak"], peak, strict=True)), "Gain or onset "+key)
            errors[key] = err
            peaks.extend(peak)
    require(abs(max(peaks)*gain-.71) < 2e-6, "WAV normalisation")
    return {"errors":errors, "words":FRAMES*2*len(ORDER), "sha256":track["sha256"]}
