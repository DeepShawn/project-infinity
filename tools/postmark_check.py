"""Independent reading of canonical exports in the automated round trip.

This is deliberately scoped to the small v22 regression files. It never
imports a journey or grants validity to a file. The game checks the content
of every supported document and is the only reader used during play.
"""
import math
import struct
import zlib


LIMIT = 1 << 20
HEADER = "∞P".encode() + bytes([1])
MASK = (1 << 64) - 1


def check(ok, why):
    if not ok:
        raise ValueError("星印复算 " + why)


class Reader:
    def __init__(self, body):
        self.body = body
        self.pos = 0

    def done(self):
        return self.pos == len(self.body)

    def take(self, n):
        start = self.pos
        self.pos += n
        check(0 <= n and self.pos <= len(self.body), "长度越界")
        return self.body[start:self.pos]

    def number(self):
        value = 0
        for shift in range(0, 64, 7):
            b, = self.take(1)
            value |= (b & 127) << shift
            if not b & 128:
                check((not shift or b) and value <= MASK, "整数越界")
                return value
        raise ValueError("星印复算 整数过长")


def unpack(body, *, header=HEADER):
    check(9 < len(body) <= LIMIT and body.startswith(header), "容器头")
    checksum, = struct.unpack_from("<I", body, 5)
    check(checksum == zlib.crc32(body[9:]), "校验值")
    stream = Reader(body[9:])
    size = stream.number()
    check(size <= LIMIT, "体积上限")
    raw = bytearray()
    while True:
        literal = stream.number()
        check(len(raw) + literal <= size, "原文段长度")
        raw.extend(stream.take(literal))
        if len(raw) == size:
            break
        length, distance = stream.number(), stream.number()
        check(0 < distance <= min(65535, len(raw)) and 5 <= length <= size-len(raw),
              "回指越界")
        # Repetitions may overlap their own source window.
        pattern = raw[-distance:] if length >= distance else raw[len(raw)-distance:len(raw)-distance+length]
        raw.extend((pattern * ((length + len(pattern) - 1) // len(pattern)))[:length])
    check(stream.done(), "压缩块结尾")
    data = Reader(bytes(raw))
    result = {}
    count = data.number()
    check(0 < count <= 32, "块数")
    for _ in range(count):
        name = data.take(4)
        check(name not in result, "重复块")
        result[name] = data.take(data.number())
    check(data.done(), "数据块结尾")
    return result


def mix(x):
    for shift, product in ((30, 0xBF58476D1CE4E5B9), (27, 0x94D049BB133111EB)):
        x = ((x ^ (x >> shift)) * product) & MASK
    return x ^ (x >> 31)


def words(data):
    for i in range(0, len(data), 8):
        yield int.from_bytes(data[i:i+8], "little")
    yield len(data)


def digest(values):
    state = 0xCBF29CE484222325
    for word in values:
        rotated = (state >> 59) | ((state << 5) & MASK)
        state = (mix(rotated ^ word) * 0x9E3779B97F4A7C15) & MASK
    return f"{mix(state):016x}"

def window_grid(pixels, target):
    """Read a wide OS window using the actual centre of its Back button.

    No readback of the engine surface. The driver observes a 1200x760
    landscape window. Recover independent X/Y scales from its centre.
    """
    w, h = target["width"], target["height"]
    check(len(pixels) == 3*w*h and w >= 1.45*h and h >= 300, "窗口像素")
    ux = (w/2 - target["x"]) / (283 - 36)
    uy = (h/2 - target["y"]) / (159 - 23)
    check(0.75 <= ux <= w/566 and abs(ux - uy) < 0.015, "窗口坐标")
    unit = (ux + uy)/2
    cx, cy = w/2 - 156*unit, h/2 + 5*unit
    step = 82 * 0.215 * unit
    radius = max(1, int(step*0.2))
    value = 0
    for j in range(8):
        for i in range(8):
            x, y = int(cx + (i - 3.5)*step), int(cy + (j - 3.5)*step)
            check(radius <= x < w-radius and radius <= y < h-radius, "窗口格心")
            peak = 0
            for dy in range(-radius, radius+1):
                for dx in range(-radius, radius+1):
                    k = 3*((y+dy)*w + x+dx)
                    peak = max(peak, sum(pixels[k:k+3]))
            check(peak <= 350 or peak >= 490, "窗口明暗")
            value = (value << 1) | int(peak >= 490)
    return f"{value:016x}"


def stars(body, version=23):
    docs = unpack(body)
    check(docs.pop(b"PASS", None) == bytes([version]) and b"PROF" in docs, f"需要第 {version} 版")
    profile = unpack(docs[b"PROF"])
    check(list(profile) == [b"PROF"], "玩家档案")
    data = profile[b"PROF"]
    prefs = struct.pack("<Bff??f??", 4, 0.8, 0.7, True, False, 1.0, False, False)
    check(data.startswith(prefs) and len(data) >= len(prefs) + 15, "设备设置未归一化")
    clock, = struct.unpack("<d", data[-8:])
    check(math.isfinite(clock) and 0 <= clock <= 3.2e10, "游玩时间")
    docs[b"PROF"] = data[:-8] + bytes(8)

    def feed():
        yield from words(b"INFINITY.POST.1")
        yield version
        for tag, raw in sorted(docs.items()):
            yield from words(tag)
            yield from words(raw)

    return digest(feed()), docs, clock


def read(path):
    with path.open("rb") as file:
        return stars(file.read(LIMIT + 1))


def verify(root, report, played):
    a, first, _ = read(root / "journey.infinity")
    b, second, t = read(root / "native/infinity-journey.infinity")
    c, last, u = read(root / "reexport.infinity")
    check(a != b and first.keys() < second.keys()
          and second.keys() - first.keys() == {b"DRF1", b"NOTE"}
          and len(first) == 14 and len(second) == 16, "桌面新增图纸")
    # Exact positions in the independent event grids. Tie the preview,
    # the active guest flight and the saved plate to the portable bytes.
    photo = bytes([1, 5, 2, 8, 1, 0xc4, 0xff, 86, 1, 16, 1, 5, 8, 0xc6, 0xff])
    check(first.get(b"LENS") == second.get(b"LENS") == photo, "底片或当前曝光丢失")
    check(b == c and second == last and played == [t, u], "原生导出与网页重寄内容")
    for key, expected in [("sentMark", a), ("nativeIn", a), ("nativeOut", b),
                          ("previewMark", b), ("returnedMark", c)]:
        mark = report.get(key, {})
        check(mark.get("code") == mark.get("visible") == expected, "文件与画面不一致 " + key)
    return a, b
