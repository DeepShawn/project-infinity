import wasmUrl from './wasm/infinity_bg.zst?url'
import { unpack, type Part, type Unpacked, type Resume, type Decoder } from './parcels'
import { decoder } from './decoder'
import { tail } from './range'

declare const __WASM_PARTS__: readonly Part[]
type Progress = (fraction: number) => void

/** Keep the compiler and every verified frame alive across one interrupted
 * download. An installed service worker must still validate a whole copy
 * against the manifest for its edition, so give that path the full retry. */
export async function engineModule(progress?: Progress, ready?: Unpacked, continued?: (bytes: number) => void): Promise<WebAssembly.Module> {
  const pool = decoder()
  let requested = false
  let whole: Response | undefined
  const resume: Resume = async (at, total, signal) => {
    if (navigator.serviceWorker?.controller) throw new TypeError('离线副本需整体验证')
    requested = true
    const r = await fetch(wasmUrl, { cache: 'no-store', signal, headers: { Range: `bytes=${at}-` } })
    if (r.status === 200) {
      // Range ignored. Reuse this very response from byte zero.
      whole = r
      throw new TypeError('服务器返回了完整的引擎文件')
    }
    const remaining = await tail(r, at, total)
    continued?.(at)
    return remaining
  }
  try {
    const response = await fetch(wasmUrl)
    return await compile(response, pool.decode, progress, ready, resume)
  } catch (error) {
    if (!requested && !(error instanceof TypeError || error instanceof WebAssembly.CompileError ||
      error instanceof DOMException && ['AbortError', 'NetworkError'].includes(error.name))) throw error
    const message = '引擎读取中断，请联网后重试。'
    if (requested && !whole) throw new Error(message, { cause: error })
    progress?.(0)
    console.warn('引擎传输中断，将从头重读一次。')
    try {
      const response = whole ?? await fetch(wasmUrl, { cache: 'no-store' })
      return await compile(response, pool.decode, progress, ready)
    } catch (cause) {
      throw new Error(message, { cause })
    }
  } finally {
    pool.close()
  }
}

async function compile(r: Response, decode: Decoder, progress?: Progress, ready?: Unpacked, resume?: Resume): Promise<WebAssembly.Module> {
  ready?.(0, __WASM_PARTS__.length)
  if (!r.ok) throw new Error(`引擎无法下载（${r.status}）`)
  if (!r.body) throw new TypeError('没有收到引擎文件')
  const body = unpack(r.body, __WASM_PARTS__, progress, ready, resume, decode)
  // GitHub Pages and exported builds can provide different content types.
  const response = new Response(body, { headers: { 'content-type': 'application/wasm' } })
  if (typeof WebAssembly.compileStreaming === 'function') return WebAssembly.compileStreaming(response)
  return (WebAssembly as { compile(b: BufferSource): Promise<WebAssembly.Module> }).compile(await response.arrayBuffer())
}
