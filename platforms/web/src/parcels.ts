import { decompress } from 'fzstd'

// The table travels in the JS module, not in an untrusted network frame.
export type Part = readonly [bytes: number, raw: number, crc: number]
export type Unpacked = (count: number, total: number) => void
const table = Uint32Array.from({length: 256}, (_, n) => {
  for (let i = 0; i < 8; ++i) n = n & 1 ? (n >>> 1) ^ 0xedb88320 : n >>> 1
  return n
})
function check(block: Uint8Array) {
  let n = -1
  for (let i = 0; i < block.length; ++i) n = (n >>> 8) ^ table[(n ^ block[i]) & 255]
  return (n ^ -1) >>> 0
}

/** Decode one independent frame per pull. A single HTTP chunk can contain
 * many frames, or the framing may cut through every header. Never ask the
 * Zstandard frame for an allocation size. SW integrity is checked separately. */
export function unpack(input: ReadableStream<Uint8Array>, parts: readonly Part[], progress?: (f: number) => void, ready?: Unpacked) {
  const reader = input.getReader()
  const total = parts.reduce((n, p) => n + p[0], 0)
  let chunk: Uint8Array = new Uint8Array()
  let at = 0, frame = 0, received = 0, stopped = false
  function release() {
    stopped = true
    chunk = new Uint8Array()
    reader.releaseLock()
  }
  function abort(reason: unknown) {
    stopped = true
    return reader.cancel(reason).finally(release)
  }
  async function refill() {
    while (at === chunk.length) {
      const r = await reader.read()
      if (r.done) return false
      chunk = r.value
      at = 0
      received += chunk.length
      if (received > total) throw new TypeError('引擎文件过长')
      progress?.(0.90 * (received / total))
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
        const [length, raw, crc] = parts[frame++]
        const packed = new Uint8Array(length)
        let start = 0
        while (start < length) {
          if (!(await refill())) throw new TypeError('引擎传输不完整')
          if (stopped) return
          const count = Math.min(chunk.length - at, length - start)
          packed.set(chunk.subarray(at, at + count), start)
          at += count
          start += count
        }
        if (stopped) return
        if (check(packed) !== crc) throw new TypeError('引擎分段校验失败')
        const decoded = new Uint8Array(raw)
        if (decompress(packed, decoded) !== decoded) throw new TypeError('引擎分段异常')
        out.enqueue(decoded)
        ready?.(frame, parts.length)
      } catch (error) {
        if (stopped) return
        out.error(new TypeError('无法读取引擎分段', { cause: error }))
        await abort(error).catch(() => {})
      }
    },
    cancel: abort
  }, { highWaterMark: 0 })
}
