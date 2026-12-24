/** Does the experiments away from the page, with the very engine that runs the game. */
import { Measure, initSync, labIndex, labRun } from './wasm/infinity.js'

export type Order = { module: WebAssembly.Module } | { id: number; run: string } | { id: number; measure: string; time: number }
const me = self as unknown as { onmessage(e: MessageEvent<Order>): void; postMessage(m: unknown): void }
me.onmessage = ({ data }) => {
  if ('module' in data) { initSync({ module: data.module }); me.postMessage({ id: 0, out: labIndex() }); return }
  try {
    if ('run' in data) {
      const from = performance.now(), out = labRun(data.run)
      me.postMessage({ id: data.id, ms: performance.now() - from, out })
      return
    }
    const m = new Measure(data.measure)
    // The first time everything is cold, and phones raise their clocks only when there is work.
    const warm = performance.now()
    do m.go(); while (performance.now() - warm < data.time / 3)
    const from = performance.now()
    let done = 0, now = from
    do { done += m.go(); now = performance.now() } while (now - from < data.time)
    m.free()
    me.postMessage({ id: data.id, ms: now - from, out: (done * 1000) / (now - from) })
  } catch (e) { me.postMessage({ id: data.id, error: String(e) }) }
}
