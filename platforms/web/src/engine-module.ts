import wasmUrl from './wasm/infinity_bg.zst?url'
import { unpack, type Part, type Unpacked } from './parcels'

declare const __WASM_PARTS__: readonly Part[]
type Progress = (fraction: number) => void

/** Keep the engine off the JS heap when streaming is available. A browser
 * can return a successful response and then abort the body during a cache
 * write. Retry that transfer once, asking the HTTP cache to stay out of it.
 * A service worker may repair a damaged copy only after checking the new
 * response against its own manifest. No retry for an HTTP error. */
export async function engineModule(progress?: Progress, ready?: Unpacked): Promise<WebAssembly.Module> {
  try {
    return await attempt('default', progress, ready)
  } catch (error) {
    // A failed ReadableStream can surface as a TypeError, AbortError or a
    // truncated module. A second failure goes to the normal launch error UI.
    if (!(error instanceof TypeError || error instanceof WebAssembly.CompileError ||
      error instanceof DOMException && ['AbortError', 'NetworkError'].includes(error.name))) throw error
    progress?.(0)
    console.warn('引擎传输中断，将跳过浏览器缓存重读一次。')
    try {
      return await attempt('no-store', progress, ready)
    } catch (cause) {
      // Engines report a broken response stream in different languages.
      // Keep that diagnosis for the developer, give the player an action.
      throw new Error('引擎读取中断，请联网后重试。', { cause })
    }
  }
}

async function attempt(cache: RequestCache, progress?: Progress, ready?: Unpacked): Promise<WebAssembly.Module> {
  ready?.(0, __WASM_PARTS__.length)
  const r = await fetch(wasmUrl, { cache })
  if (!r.ok) throw new Error(`引擎无法下载（${r.status}）`)
  if (!r.body) throw new TypeError('没有收到引擎文件')
  const body = unpack(r.body, __WASM_PARTS__, progress, ready)
  // GitHub Pages and exported builds can provide different content types.
  const response = new Response(body, { headers: { 'content-type': 'application/wasm' } })
  if (typeof WebAssembly.compileStreaming === 'function') return WebAssembly.compileStreaming(response)
  return (WebAssembly as { compile(b: BufferSource): Promise<WebAssembly.Module> }).compile(await response.arrayBuffer())
}
