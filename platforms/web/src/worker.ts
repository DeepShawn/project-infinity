/** A second copy of the engine that grows planets and solves chambers while the first one draws. */
import { initSync, work } from './wasm/infinity.js'

type Order = { module: WebAssembly.Module } | { id: number; task: Uint8Array }
const me = self as unknown as { onmessage(e: MessageEvent<Order>): void; postMessage(m: unknown, move?: Transferable[]): void }
me.onmessage = ({ data }) => {
  if ('module' in data) { initSync({ module: data.module }); me.postMessage({ ready: true }); return }
  const out = work(data.task)
  me.postMessage({ id: data.id, out }, [out.buffer])
}
