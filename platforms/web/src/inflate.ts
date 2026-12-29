import { local } from './parcels'

const port = self as unknown as {
  onmessage(e: MessageEvent<{ packed: Uint8Array; raw: number }>): void
  postMessage(data: Uint8Array, transfer: Transferable[]): void
}
port.onmessage = ({ data }) => {
  const plain = local(data.packed, data.raw)
  port.postMessage(plain, [plain.buffer])
}
