"""Recover the Web engine without npm packages, the Vite table or game code.

Node >= 22.15 supplies only standard Zstandard decompression. Input can
also be a file already unpacked by a local zstd tool. No Wasm is executed.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

CHUNK = 128 * 1024
WASM = b"\0asm\x01\0\0\0"
LANES = b"INFL\x01\0\0\0"
ZSTD = bytes.fromhex("28b52ffd")
BOUND = 16 * 1024 * 1024


def size_at(buf, i):
    n = 0
    for shift in range(0, 35, 7):
        if i >= len(buf):
            break
        b = buf[i]
        i += 1
        n += (b & 127) << shift
        if b < 128 and n < 1 << 32:
            return i, n
    raise ValueError("invalid section length")


def slabs(buf):
    found = None
    i = 8
    while i < len(buf):
        number = buf[i]
        i, size = size_at(buf, i + 1)
        end = i + size
        if end > len(buf):
            raise ValueError("section goes past end of module")
        if number == 10:
            if found is not None:
                raise ValueError("multiple code sections")
            found = range((i + CHUNK - 1) // CHUNK, end // CHUNK)
        i = end
    return found or ()


def join(block):
    # Pop a deque from either end. An operand left unfinished by the
    # end of the block never consumes a byte from the following block.
    from collections import deque
    pool = deque(block)
    out = bytearray()
    while pool:
        op = pool.popleft()
        out.append(op)
        if op in (67, 68):
            for _ in range(min(len(pool), 4 if op == 67 else 8)):
                out.append(pool.popleft())
        elif op in (2, 3, 4, 12, 13, 14, 16, 17, 18, 19, 32, 33, 34, 63, 64, 65, 66, 210) or 40 <= op <= 62:
            count = 2 if op in (17, 19) or 40 <= op <= 62 else 1
            while count and pool:
                b = pool.pop() if 32 <= op <= 34 else pool.popleft()
                out.append(b)
                count -= int(b < 128)
    return out


def check_envelope(data):
    # Exactly one dictionary-free frame. Reject unbounded windows and
    # trailing input before invoking a native decoder.
    if len(data) < 9 or not data.startswith(ZSTD) or data[4] & 31:
        raise ValueError("unknown frame envelope")
    flag = data[4]
    single = bool(flag & 32)
    pos = 5 if single else 6
    width = (1 << (flag >> 6)) if flag >= 64 else int(single)
    if width > 4 or (not single and data[5] > 80):
        raise ValueError("unsupported window or size")
    size = int.from_bytes(data[pos:pos+width], "little") + (256 if width == 2 else 0)
    if size > BOUND or (single and size > 1024 * 1024):
        raise ValueError("unsupported frame size")
    pos += width
    while pos + 3 <= len(data):
        word = int.from_bytes(data[pos:pos+3], "little")
        kind, count = (word >> 1) & 3, word >> 3
        if kind == 3 or count > CHUNK:
            raise ValueError("invalid block")
        pos += 3 + (1 if kind == 1 else count)
        if word & 1:
            if pos == len(data):
                return
            break
    raise ValueError("incomplete or trailing data")


def recover(data):
    if len(data) > BOUND:
        raise ValueError("input too large")
    if data.startswith(ZSTD):
        check_envelope(data)
        code = ("const data=require('node:fs').readFileSync(0);"
                "const {zstdDecompressSync}=require('node:zlib');"
                "process.stdout.write(zstdDecompressSync(data,{maxOutputLength:16777216}))")
        data = subprocess.run(["node", "-e", code], input=data, stdout=subprocess.PIPE,
                              check=True, timeout=90).stdout
    if data.startswith(WASM):
        return data, 0
    if not data.startswith(LANES):
        raise ValueError("unknown payload")
    where = slabs(data)
    if not where:
        raise ValueError("empty filtered section")
    output = bytearray(data)
    output[:8] = WASM
    for j in where:
        block = slice(j * CHUNK, (j+1) * CHUNK)
        output[block] = join(data[block])
    return bytes(output), len(where)


def read(path):
    with path.open("rb") as f:
        data = f.read(BOUND + 1)
    if len(data) > BOUND:
        raise ValueError("file too large")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--check", type=Path, help="compare every byte with a local .wasm")
    parser.add_argument("--write", type=Path, help="write to a new file without overwriting")
    args = parser.parse_args()
    packed = read(args.source)
    result, blocks = recover(packed)
    if args.check and read(args.check) != result:
        raise ValueError("recovered file differs from reference")
    if args.write:
        with args.write.open("xb") as f:
            f.write(result)
    print(json.dumps({"input": len(packed), "inputSHA256": hashlib.sha256(packed).hexdigest(),
                      "filtered": blocks, "wasm": len(result),
                      "wasmSHA256": hashlib.sha256(result).hexdigest(),
                      "compared": args.check is not None}, indent=2))


if __name__ == "__main__":
    main()
