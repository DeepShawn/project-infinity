// node --experimental-strip-types benchmarks/parcel.mjs path/to/infinity_bg.wasm [--compare|--built]
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { constants as k, brotliCompressSync, gzipSync, zstdCompressSync, zstdDecompressSync } from 'node:zlib'
import { pack } from '../platforms/web/pack.ts'
import { packEngine } from '../platforms/web/stow.ts'
import { unpack } from '../platforms/web/src/parcels.ts'

const [file, option] = process.argv.slice(2)
assert(file && (!option || option === '--compare' || option === '--built'))
const input = readFileSync(file)
assert(WebAssembly.validate(input))
const hash = b => createHash('sha256').update(b).digest('hex')
const summary = {
  node: process.version, zstd: process.versions.zstd, brotli: process.versions.brotli,
  raw: input.length, sha256: hash(input)
}

// Include the cost of creating independent frames. These are local packing
// times, not a prediction of the time spent on a player's device.
function compare() {
  const gzip6 = gzipSync(input).length
  const gzip9 = gzipSync(input, {level: 9}).length
  const br10 = brotliCompressSync(input, {params: {[k.BROTLI_PARAM_QUALITY]: 10}}).length
  const windows = []
  for (const [Kib, level] of [[65536,19], [128,16], [256,16], [256,19], [512,16], [1024,16]]) {
    const length = 1024 * Kib
    const start = performance.now()
    const blocks = []
    for (let at = 0; at < input.length; at += length) {
      blocks.push(zstdCompressSync(input.subarray(at, at + length), {params: {[k.ZSTD_c_compressionLevel]: level}}))
    }
    const body = Buffer.concat(blocks)
    const packingMs = +(performance.now() - start).toFixed(2)
    assert.deepEqual(zstdDecompressSync(body, {maxOutputLength: input.length}), input)
    windows.push({Kib, level, parts: blocks.length, bytes: body.length,
      largest: Math.max(...blocks.map(b => b.length)), packingMs})
  }
  return {gzip6, gzip9, br10, windows}
}

async function validate({parts, body}) {
  const trials = []
  // Only one frame is available per pull during a fault trial. This lets
  // us detect any read past the damaged frame, including speculative reads.
  async function trial(chunk, fault = -1, maskFault = false) {
    let at = 0, pulls = 0, last = 0, cancelled = false, raw = 0, spans = 0
    const wire = Buffer.from(body)
    // Removing a selector leaves every compressed byte and its CRC
    // untouched. The restored Wasm checksum must catch the mismatch.
    const table = maskFault ? structuredClone(parts) : parts
    if (maskFault) table[fault].pop()
    else if (fault >= 0) {
      const offset = parts.slice(0, fault).reduce((s, p) => s + p[0], 0)
      wire[offset + (parts[fault][0] >> 1)] ^= 4
    }
    const source = new ReadableStream({
      pull(c) {
        if (at >= wire.length) { c.close(); return }
        const length = chunk === 'frame' ? parts[pulls][0] : chunk
        const n = Math.min(wire.length - at, length)
        c.enqueue(wire.subarray(at, at + n))
        at += n
        pulls++
      },
      cancel() { cancelled = true }
    }, {highWaterMark: 0})
    const t0 = performance.now()
    const stream = unpack(source, table, v => { assert(v >= last && v <= .90); last = v })
    const reader = stream.getReader()
    let firstReadBytes = 0, firstMs = 0
    for (;;) {
      if (spans === fault) {
        await assert.rejects(reader.read(), error =>
          /无法读取引擎分段/.test(error.message) &&
          (!maskFault || /引擎展开校验失败/.test(error.cause?.message)))
        assert(cancelled)
        assert.equal(pulls, fault + 1)
        return
      }
      const {done, value} = await reader.read()
      if (done) break
      if (!spans) {
        firstReadBytes = at
        firstMs = +(performance.now() - t0).toFixed(2)
      }
      assert.equal(value.length, parts[spans][1])
      assert.equal(Buffer.compare(value, input.subarray(raw, raw + value.length)), 0)
      raw += value.length
      spans++
    }
    const endMs = +(performance.now() - t0).toFixed(2)
    assert.equal(fault, -1)
    assert.equal(raw, input.length)
    assert.equal(last, .90)
    assert.equal(spans, parts.length)
    assert(!source.locked)
    if (chunk === 'frame' && spans > 1) assert.equal(firstReadBytes, parts[0][0])
    trials.push({chunk, pulls, parts: spans, firstReadBytes, firstMs, endMs})
  }
  for (const q of [65536, 253, 'frame', body.length, 5157, 1009, 'frame', 32768]) await trial(q)
  let wrongSelectors = 0
  for (let j = 0; j < parts.length; j++) {
    await trial('frame', j)
    if (parts[j][4]) {
      await trial('frame', j, true)
      wrongSelectors++
    }
  }
  const from = () => unpack(new Response(body).body, parts)
  const parsed = await WebAssembly.compileStreaming(new Response(from(), {headers: {'Content-Type': 'application/wasm'}}))
  const expected = await WebAssembly.compile(input)
  assert.deepEqual(WebAssembly.Module.exports(parsed), WebAssembly.Module.exports(expected))
  assert.deepEqual(WebAssembly.Module.imports(parsed), WebAssembly.Module.imports(expected))
  const whole = new Uint8Array(await new Response(from()).arrayBuffer())
  assert.equal(hash(whole), hash(input))
  const fallback = WebAssembly.validate(whole)
  assert(fallback)
  return {packed: body.length, wire: hash(body), parts, trials, damaged: parts.length, wrongSelectors, fallback}
}

async function regression() {
  const original = await validate(pack(input))
  if (option !== '--built') return original
  assert(file.endsWith('.wasm'))
  const candidate = packEngine(input)
  assert(candidate.body.equals(readFileSync(file.slice(0,-5)+'.zst')), 'test the actual deployment bytes')
  const checked = await validate(candidate)
  assert(checked.wrongSelectors > 1, 'release engine must exercise filtered code')
  assert(checked.packed < original.packed, 'no transport size gain')
  return { original, ...checked, saved:original.packed - checked.packed }
}

console.log(JSON.stringify({...summary, ...(option === '--compare' ? compare() : await regression())}, null, 2))
