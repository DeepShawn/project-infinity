import { constants, crc32, zstdCompressSync } from 'node:zlib'
import type { Part } from './src/parcels.ts'

// Each slice is a standalone Zstandard frame. A normal zstd decoder can
// reconstruct the original module without the game or the table.
export const stride = 256 * 1024
export function pack(input: Uint8Array, level = 16) {
  const frames: Uint8Array[] = []
  const parts: Part[] = []
  for (let offset = 0; offset < input.byteLength; offset += stride) {
    const raw = input.subarray(offset, offset + stride)
    const frame = zstdCompressSync(raw, { params: { [constants.ZSTD_c_compressionLevel]: level } })
    parts.push([frame.byteLength, raw.byteLength, crc32(frame)])
    frames.push(frame)
  }
  return { parts, body: Buffer.concat(frames) }
}
