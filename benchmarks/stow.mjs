// Run from the repository root with Node 24 after tools/build-web.sh.
// node benchmarks/stow.mjs [path/to/infinity_bg.wasm] [pairs]
// Paired decoder CPU on the host. No worker messages, CRC checks, network,
// WebAssembly compilation or rendering in the measurement. See transfer.mjs
// for a separate browser comparison with the same Rust module.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { gzipSync, zstdDecompressSync } from 'node:zlib'
import { pack } from '../platforms/web/pack.ts'
import { packEngine, moduleBytes } from '../platforms/web/stow.ts'
import { reader } from '../platforms/web/src/parcels.ts'
import { slab } from '../platforms/web/src/lanes.ts'

const raw = readFileSync(process.argv[2] || 'platforms/web/src/wasm/infinity_bg.wasm')
const pairs = Number(process.argv[3] || 9)
assert(Number.isInteger(pairs) && pairs >= 3 && pairs <= 99)
assert(WebAssembly.validate(raw))
const checksum = data => createHash('sha256').update(data).digest('hex')

function run(id, { body, parts }) {
  const file = moduleBytes(zstdDecompressSync(body, { maxOutputLength: raw.length }))
  assert(raw.equals(file))
  let pos = 0, filtered = 0
  const chunks = parts.map(([length, size, , , mask], i) => {
    assert(size > 0 && size <= (i ? 2 : 1) * slab)
    const packed = body.subarray(pos, pos += length)
    if (mask & 1) filtered++
    if (mask & 2) filtered++
    return { packed, raw: size, first: i === 0, last: i === parts.length - 1, mask }
  })
  assert.equal(pos, body.length)
  const samples = []
  const measure = record => {
    const pre = process.cpuUsage()
    const decoded = chunks.map(reader())
    const { user, system } = process.cpuUsage(pre)
    assert(raw.equals(Buffer.concat(decoded)))
    if (record) samples.push(user + system)
  }
  function report() {
    const sorted = samples.slice().sort((a,b) => a-b)
    return { id, packed: body.length, gzip: gzipSync(body).byteLength,
      groups: chunks.length, filtered, wireSHA256: checksum(body),
      medianCPUus: sorted[sorted.length >> 1], samples }
  }
  return {measure,report}
}

const regular = run('zstd', pack(raw))
const lanes = run('stow', packEngine(raw))
for (let i = -2; i < pairs; ++i) {
  const order = i % 2 ? [lanes, regular] : [regular, lanes]
  for (const test of order) test.measure(i >= 0)
}
const a = regular.report(), b = lanes.report()
console.log(JSON.stringify({
  node:process.version, zstd:process.versions.zstd, platform:process.platform, arch:process.arch,
  wasm:raw.length, wasmSHA256:checksum(raw), slab, baseline:a, candidate:b,
  saved:a.packed - b.packed, savedGzip:a.gzip - b.gzip,
  extraDecoderCPUus:b.medianCPUus - a.medianCPUus
}, null, 2))
