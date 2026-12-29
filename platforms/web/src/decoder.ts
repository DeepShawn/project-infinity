import { local, type Decoder } from './parcels'

/** One in-flight task, bounded by the packer's cut. Keep the compressed
 * frame until the result arrives so a lost worker never requires another
 * HTTP request. Transferring the output avoids a second copy of plain Wasm. */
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

  const decode: Decoder = async (packed, raw) => {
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
        try { current.postMessage({ packed, raw }) } catch { close() }
      })
      if (plain) return plain
    }
    // Give the loading UI a turn between synchronous decodes.
    await new Promise<void>(resolve => setTimeout(resolve, 0))
    return local(packed, raw)
  }
  return { decode, close }
}
