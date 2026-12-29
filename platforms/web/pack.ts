import { constants, crc32, zstdCompressSync } from 'node:zlib'
import type { Part } from './src/parcels.ts'

// Release the first 128 KiB of plain Wasm to the streaming compiler early.
// Grow the window only after that. Each cut stays independently decodable.
export const first = 128 * 1024
export const limit = 768 * 1024
export function pack(input: Uint8Array, level = 19) {
  const frames: Uint8Array[] = []
  const parts: Part[] = []
  let size = first
  for (let offset = 0; offset < input.byteLength;) {
    const raw = input.subarray(offset, offset + size)
    const frame = zstdCompressSync(raw, { params: { [constants.ZSTD_c_compressionLevel]: level } })
    parts.push([frame.byteLength, raw.byteLength, crc32(frame)])
    frames.push(frame)
    offset += raw.byteLength
    size = Math.min(limit, size * 2)
  }
  return { parts, body: Buffer.concat(frames) }
}
