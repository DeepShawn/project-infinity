import { reader, type Chunk, type Decoder } from './parcels'

/** The worker keeps the rolling history. If it retires mid-frame, the
 * compressed prefix can reconstruct it once without fetching more data
 * or sending duplicate bytes to the streaming compiler. */
export function decoder() {
  let worker: Worker | undefined
  let retire: (() => void) | undefined
  const close = () => {
    worker?.terminate()
    worker = undefined
    retire?.()
  }
  try {
    worker = new Worker(new URL('./inflate.ts', import.meta.url), { type: 'module', name: 'infinity-inflate' })
    worker.onerror = event => { event.preventDefault(); close() }
    worker.onmessageerror = close
  } catch { close() }

  const prefix: Chunk[] = []
  const read = reader()
  const decode: Decoder = async (packed, raw, first, last, mask) => {
    if (first) prefix.length = 0
    const chunk = { packed, raw, first, last, mask }
    if (worker) {
      const plain = await new Promise<Uint8Array<ArrayBuffer> | undefined>(resolve => {
        const current = worker!
        const timer = setTimeout(close, 2500)
        function finish(value?: Uint8Array<ArrayBuffer>) {
          clearTimeout(timer)
          current.onmessage = null
          retire = undefined
          resolve(value)
        }
        retire = () => finish()
        current.onmessage = event => {
          const bytes: unknown = event.data
          if (bytes instanceof Uint8Array && bytes.buffer instanceof ArrayBuffer &&
              bytes.byteLength === raw && bytes.buffer.byteLength === raw) finish(new Uint8Array(bytes.buffer))
          else close()
        }
        try { current.postMessage(chunk) } catch { close() }
      })
      if (plain) {
        if (last) prefix.length = 0
        else prefix.push(chunk)
        return plain
      }
    }
    // Yield between replays to keep the loading UI responsive.
    for (const part of prefix) {
      await new Promise<void>(resolve => setTimeout(resolve, 0))
      read(part)
    }
    prefix.length = 0
    await new Promise<void>(resolve => setTimeout(resolve, 0))
    return read(chunk)
  }
  return { decode, close }
}
