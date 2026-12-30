import { reader, type Chunk } from './parcels'

const read = reader()

const port = self as unknown as {
  onmessage(e: MessageEvent<Chunk>): void
  postMessage(data: Uint8Array, transfer: Transferable[]): void
}
port.onmessage = ({ data }) => {
  const plain = read(data)
  port.postMessage(plain, [plain.buffer])
}
