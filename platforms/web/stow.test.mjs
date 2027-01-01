import assert from 'node:assert/strict'
import { test } from 'node:test'
import { crc32, zstdDecompressSync } from 'node:zlib'
import { packEngine, moduleBytes } from './stow.ts'
import { restorer, separate, slab, wasm, lanes } from './src/lanes.ts'
import { reader, unpack } from './src/parcels.ts'
import { first } from './pack.ts'

function vu(n) {
  const bytes = []
  while (n >= 128) { bytes.push((n & 127) | 128); n >>>= 7 }
  bytes.push(n)
  return bytes
}

// A real module. Varying, two-byte local numbers mix with a fixed
// instruction sequence. The custom section overlaps a slab border.
function fixture() {
  const head = Buffer.from([...wasm, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0])
  const code = [1, ...vu(256), 127]
  let seed = 0
  for (let i = 0; i < 80000; ++i) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    code.push(32, ...vu(seed >>> 24), 65, 1, 106, 33, ...vu((seed >>> 12) & 255))
  }
  code.push(11)
  const body = Buffer.concat([Buffer.from([1, ...vu(code.length)]), Buffer.from(code)])
  const custom = Buffer.alloc(slab + 8, 32)
  custom[0] = 0
  return Buffer.concat([head, Buffer.from([10, ...vu(body.length)]), body,
    Buffer.from([0, ...vu(custom.length)]), custom])
}

const raw = fixture()
const { parts, body } = packEngine(raw, 9)

test('permutation round trips arbitrary bytes, incomplete operands and offset views', () => {
  assert.equal(slab, first)
  const restore = restorer()
  const src = new Uint8Array(slab * 2)
  const buff = new Uint8Array(slab * 2 + 16).fill(250)
  const view = buff.subarray(8, 8 + slab * 2)
  let seed = 8821
  for (let i = 0; i < 18; i++) {
    if (i < 8) {
      const op = [32,33,34,68,202,40,19,4][i]
      src.fill(255)
      src[0] = op
      src[slab] = op
    } else {
      for (let j = 0; j < src.length; ++j) {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
        src[j] = seed >>> 24
      }
      src[slab - 1] = src[2 * slab - 2] = i & 1 ? 32 : 68
      src[2 * slab - 1] = 200
    }
    for (const mask of [1, 2, 3]) {
      view.set(src)
      if (mask & 1) separate(src.subarray(0, slab), view.subarray(0, slab))
      if (mask & 2) separate(src.subarray(slab), view.subarray(slab))
      restore(view, mask, false)
      assert.deepEqual(view, src)
      assert.ok(buff.subarray(0,8).every(v => v === 250))
      assert.ok(buff.subarray(-8).every(v => v === 250))
    }
  }
})

test('filter only complete code slabs, restore from file or from streaming manifest', async () => {
  assert(WebAssembly.validate(raw))
  const filtered = zstdDecompressSync(body)
  assert.deepEqual([...filtered.subarray(0, 8)], lanes)
  assert.deepEqual(filtered.subarray(8, slab), raw.subarray(8, slab))
  assert.deepEqual(filtered.subarray(-slab), raw.subarray(-slab))
  assert.notDeepEqual(filtered.subarray(slab, slab*2), raw.subarray(slab, slab*2))
  assert.deepEqual(moduleBytes(filtered), raw)
  assert.deepEqual(moduleBytes(Buffer.from(raw)), raw)
  assert.equal(parts[0][4], 4)
  assert.ok(parts.some(p => p[4] === 3))
  let offset = 0, plain = 0
  const decode = reader()
  for (const [size, length, crc, expanded, mask] of parts) {
    const packed = body.subarray(offset, offset+size)
    assert.equal(crc, crc32(packed))
    const expected = raw.subarray(plain, plain + length)
    assert.equal(expanded, crc32(expected))
    const chunk = decode({packed, raw: length, first: !offset, last: offset+size === body.length, mask})
    assert(expected.equals(chunk))
    offset += size
    plain += length
  }
  assert.equal(offset, body.length)
  assert.equal(plain, raw.length)
  const stream = b => new Response(b).body
  const received = []
  const reconnect = async (at, total) => {
    received.push(at)
    assert.equal(total, body.length)
    return stream(body.subarray(at))
  }
  const cut = parts[0][0]+parts[1][0]
  const chunks = unpack(stream(body.subarray(0,cut+2)), parts, undefined, undefined, reconnect)
  assert.deepEqual(Buffer.from(await new Response(chunks).arrayBuffer()), raw)
  assert.deepEqual(received, [cut])
  const broken = structuredClone(parts)
  broken[1].pop()
  const bad = unpack(stream(body), broken)
  await assert.rejects(new Response(bad).arrayBuffer(), e => /展开校验/.test(e.cause?.message))
})

test('reject unsupported markers, out-of-range reads, bad sections and selector bits', () => {
  const restore = restorer()
  const header = Buffer.from(lanes)
  for (const mask of [-1, 0, 0.5, NaN, 4, 5, 256]) assert.throws(() => restore(header,mask,false))
  for (const mask of [0, 1, 2, 3]) assert.throws(() => restore(header,mask,true))
  assert.throws(() => restore(Buffer.alloc(slab-1),1,false), /长度/)
  assert.throws(() => restore(Buffer.alloc(2*slab-1),2,false), /长度/)
  const short = raw.subarray(0, 2*slab-1)
  const before = Buffer.from(short)
  assert.throws(() => restore(short,3,false), /长度/)
  assert.deepEqual(short, before)
  for (const data of [[], [...lanes], [...lanes, 10, 30], [...lanes, 1, 128],
    [...lanes, 10, 128, 128, 128, 128, 128, 0], [73,78,70,76,2,0,0,0]]) {
    assert.throws(() => moduleBytes(Buffer.from(data)))
  }
  assert.throws(() => packEngine(header))
  const tiny = Buffer.from(wasm)
  assert.deepEqual(zstdDecompressSync(packEngine(tiny).body), tiny)
})
