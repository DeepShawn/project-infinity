import { Decompress } from 'fzstd'
import { restorer, slab } from './lanes.ts'

// Only the build-time table supplies output lengths. An incoming frame
// never decides how big a buffer to give the decompressor.
export type Part = readonly [bytes: number, raw: number, crc: number, expanded: number, mask?: number]
export type Unpacked = (count: number, total: number) => void
export type Resume = (at: number, total: number, signal: AbortSignal) => Promise<ReadableStream<Uint8Array>>
export type Decoder = (packed: Uint8Array, raw: number, first: boolean, last: boolean, mask?: number) => Promise<Uint8Array<ArrayBuffer>>
const table = Uint32Array.from({length: 256}, (_, n) => {
  for (let i = 0; i < 8; ++i) n = n & 1 ? (n >>> 1) ^ 0xedb88320 : n >>> 1
  return n
})
function check(block: Uint8Array) {
  let n = -1
  for (let i = 0; i < block.length; ++i) n = (n >>> 8) ^ table[(n ^ block[i]) & 255]
  return (n ^ -1) >>> 0
}

// Only accept the dictionary-free, checksum-free envelope emitted by our
// packer. Check the history bound *before* fzstd allocates its window.
// RFC 8878 §3.1.1.1. The high two bits select the content size width.
export function frameHeader(data: Uint8Array) {
  const flags = data[4]
  const single = (flags >> 5) & 1
  const width = flags >> 6 ? 1 << (flags >> 6) : single
  const start = 6 - single
  const end = start + width
  let size = width === 2 ? 256 : 0
  for (let i = 0; i < width; ++i) size += data[start+i] * 2 ** (8*i)
  if (end + 3 > data.length || data[0] !== 40 || data[1] !== 181 || data[2] !== 47 ||
      data[3] !== 253 || (flags & 31) || width > 4 ||
      (single ? size > 1048576 : data[5] > 80)) throw new TypeError('引擎窗口异常')
  return end
}

export type Chunk = { packed: Uint8Array; raw: number; first: boolean; last: boolean; mask?: number }
export function reader() {
  const restore = restorer()
  let stream: Decompress | undefined
  let target: Uint8Array, written = 0, done = false
  return ({packed, raw, first, last, mask}: Chunk) => {
    if (first) {
      frameHeader(packed)
      done = false
      stream = new Decompress((block, end) => {
        target.set(block, written)
        written += block.length
        done = end === true
      })
    }
    if (!stream || done || !Number.isSafeInteger(raw) || raw < 0 || raw > 2 * slab) throw new TypeError('引擎分段异常')
    const plain = new Uint8Array(raw)
    target = plain
    written = 0
    stream.push(packed, last)
    if (written !== raw || done !== last) throw new TypeError('引擎分段长度异常')
    if (mask !== undefined) restore(plain, mask, first)
    if (last) stream = undefined
    return plain
  }
}

/** Commit one group per pull. The stream may end mid-header or deliver the
 * entire file at once. An interrupted partial frame is thrown away, even
 * when all but its final byte has arrived. Never resume past unverified data. */
export function unpack(input: ReadableStream<Uint8Array>, parts: readonly Part[], progress?: (f: number) => void,
  ready?: Unpacked, resume?: Resume, decode?: Decoder) {
  const local = reader()
  let inputReader = input.getReader()
  const total = parts.reduce((n, p) => n + p[0], 0)
  let chunk: Uint8Array = new Uint8Array()
  let at = 0, frame = 0, received = 0, committed = 0, shown = 0, stopped = false
  let reconnecting: AbortController | undefined
  function release() {
    stopped = true
    chunk = new Uint8Array()
    inputReader.releaseLock()
  }
  function abort(reason: unknown) {
    stopped = true
    reconnecting?.abort()
    return inputReader.cancel(reason).finally(release)
  }
  async function refill() {
    while (at === chunk.length) {
      const r = await inputReader.read()
      if (r.done) return false
      chunk = r.value
      at = 0
      received += chunk.length
      if (received > total) throw new TypeError('引擎文件过长')
      if (received > shown) {
        shown = received
        progress?.(0.90 * (received / total))
      }
    }
    return true
  }
  return new ReadableStream<Uint8Array<ArrayBuffer>>({
    async pull(out) {
      try {
        if (frame === parts.length) {
          if (await refill()) throw new TypeError('引擎末尾有异常数据')
          if (!stopped) { release(); out.close() }
          return
        }
        const [length, raw, crc, expanded, mask] = parts[frame]
        const packed = new Uint8Array(length)
        let start = 0
        while (start < length) {
          try {
            if (!(await refill())) throw new TypeError('引擎传输不完整')
          } catch (error) {
            if (stopped || !resume || !committed || received >= total) throw error
            const next = resume
            resume = undefined
            reconnecting = new AbortController()
            let body: ReadableStream<Uint8Array>
            // The retry may have yielded an intact 200 response for a new
            // compiler instead. Only cancel a request while it is pending.
            try { body = await next(committed, total, reconnecting.signal) }
            finally { reconnecting = undefined }
            if (stopped) { await body.cancel().catch(() => {}); return }
            inputReader.releaseLock()
            inputReader = body.getReader()
            received = committed
            start = at = 0
            chunk = new Uint8Array()
            continue
          }
          if (stopped) return
          const count = Math.min(chunk.length - at, length - start)
          packed.set(chunk.subarray(at, at + count), start)
          at += count
          start += count
        }
        if (stopped) return
        if (check(packed) !== crc) throw new TypeError('引擎分段校验失败')
        const first = frame === 0, last = frame + 1 === parts.length
        const decoded = decode ? await decode(packed, raw, first, last, mask) : local({packed, raw, first, last, mask})
        if (stopped) return
        if (decoded.byteLength !== raw || check(decoded) !== expanded) throw new TypeError('引擎展开校验失败')
        out.enqueue(decoded)
        committed += length
        ready?.(frame + 1, parts.length)
        frame++
      } catch (error) {
        if (stopped) return
        out.error(new TypeError('无法读取引擎分段', { cause: error }))
        await abort(error).catch(() => {})
      }
    },
    cancel: abort
  }, { highWaterMark: 0 })
}
