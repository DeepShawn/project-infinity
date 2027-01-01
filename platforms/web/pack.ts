import { constants, crc32, zstdCompressSync } from 'node:zlib'
import { Decompress } from 'fzstd'
import { slab } from './src/lanes.ts'
import { frameHeader, type Part } from './src/parcels.ts'

// The transport's retry unit is smaller than the compressor's history.
// The first group is at most one Zstandard block's worth of plain code.
export const first = slab
export const limit = 2 * first
export function pack(input: Uint8Array, level = 19) {
  const body = zstdCompressSync(input, { params: {
    [constants.ZSTD_c_compressionLevel]: level,
    [constants.ZSTD_c_windowLog]: 20,
  } })
  const sizes: number[] = []
  const plain = Buffer.from(input.buffer, input.byteOffset, input.byteLength)
  let checked = 0
  // Observe each decoded block instead of assuming the compressor fills
  // every block. Its splitter may insert much shorter ones.
  new Decompress((block, end) => {
    if (!end) {
      if (!plain.subarray(checked, checked + block.length).equals(block)) throw Error('Zstd 数据不一致')
      sizes.push(block.length)
      checked += block.length
    }
  }).push(body, true)
  const parts: Part[] = []
  let offset = 0, plainOffset = 0, raw = 0, at = frameHeader(body), last = false
  function commit() {
    const slice = body.subarray(offset, at)
    parts.push([slice.length, raw, crc32(slice), crc32(plain.subarray(plainOffset, plainOffset + raw))])
    offset = at
    plainOffset += raw
    raw = 0
  }
  for (const size of sizes) {
    if (last || size > first) throw Error('Zstd 块异常')
    if (raw + size > (parts.length ? limit : first)) commit()
    const header = body.readUIntLE(at, 3)
    const kind = (header >> 1) & 3
    if (kind === 3) throw Error('Zstd 保留块')
    last = !!(header & 1)
    at += 3 + (kind === 1 ? 1 : header >>> 3)
    raw += size
  }
  if (!last || at !== body.length || checked !== input.byteLength) throw Error('Zstd 分块异常')
  commit()
  return { parts, body }
}
