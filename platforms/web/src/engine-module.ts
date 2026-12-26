import wasmUrl from './wasm/infinity_bg.wasm?url'

declare const __WASM_SIZE__: number
type Progress = (fraction: number) => void

/** Keep the engine off the JS heap when streaming is available. A browser
 * can return a successful response and then abort the body during a cache
 * write. Retry that transfer once, asking the HTTP cache to stay out of it.
 * No retry for an HTTP error, and no change to the offline asset store. */
export async function engineModule(progress?: Progress): Promise<WebAssembly.Module> {
  try {
    return await attempt('default', progress)
  } catch (error) {
    // A failed ReadableStream can surface as a TypeError, AbortError or a
    // truncated module. A second failure goes to the normal launch error UI.
    if (!(error instanceof TypeError || error instanceof WebAssembly.CompileError ||
      error instanceof DOMException && ['AbortError', 'NetworkError'].includes(error.name))) throw error
    progress?.(0)
    console.warn('引擎传输中断，将跳过浏览器缓存重读一次。')
    return attempt('no-store', progress)
  }
}

async function attempt(cache: RequestCache, progress?: Progress): Promise<WebAssembly.Module> {
  const r = await fetch(wasmUrl, { cache })
  if (!r.ok) throw new Error(`引擎无法下载（${r.status}）`)
  if (!r.body) throw new TypeError('没有收到引擎文件')
  let got = 0
  const body = progress && typeof TransformStream === 'function'
    ? r.body.pipeThrough(new TransformStream<Uint8Array, Uint8Array>({ transform(chunk, stream) {
      got += chunk.byteLength
      progress(0.9 * got / (__WASM_SIZE__ || 3e6))
      stream.enqueue(chunk)
    } }))
    : r.body
  // GitHub Pages and exported builds can provide different content types.
  const response = new Response(body, { headers: { 'content-type': 'application/wasm' } })
  if ('compileStreaming' in WebAssembly) return WebAssembly.compileStreaming(response)
  return (WebAssembly as { compile(b: BufferSource): Promise<WebAssembly.Module> }).compile(await response.arrayBuffer())
}
