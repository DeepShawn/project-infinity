import assert from 'node:assert/strict'
import { test } from 'node:test'
import { zstdDecompressSync } from 'node:zlib'
import { pack, stride } from './pack.ts'
import { unpack } from './src/parcels.ts'

const data = Buffer.alloc(stride * 2 + 11)
let seed = 56
for (let i = 0; i < data.length; i++) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  data[i] = (seed >>> 24) & (i < stride ? 255 : 7)
}
const {body, parts} = pack(data)
function stream(chunks) {
  let i = 0
  return new ReadableStream({ pull(q) {
    if (i === chunks.length) q.close()
    else q.enqueue(chunks[i++])
  } })
}
async function receive(chunks) {
  const progress = []
  const input = stream(chunks)
  const verified = []
  const result = await new Response(unpack(input, parts, n => progress.push(n),
    (count, total) => verified.push([count, total]))).arrayBuffer()
  assert.deepEqual(verified, parts.map((_, i) => [i + 1, parts.length]))
  assert.equal(input.locked, false)
  assert.equal(progress.at(-1), 0.90)
  assert.ok(progress.every((n,i) => n >= (progress[i-1] ?? 0) && n <= 0.90))
  assert.deepEqual(Buffer.from(result), data)
}
test('one frame at a time, including incompressible input and a short tail', async () => {
  assert.equal(parts.length, 3)
  assert.ok(parts[0][0] > stride)
  assert.deepEqual(zstdDecompressSync(body), data)
  await receive([body])
  const chunks = []
  for (let at = 0; at < body.length; at += 3079) chunks.push(body.subarray(at, at + 3079))
  await receive([Buffer.alloc(0), ...chunks])
  for (const cut of [1, 4, parts[0][0]-1, parts[0][0], parts[0][0]+1, body.length-1])
    await receive([body.subarray(0, cut), body.subarray(cut)])
})
test('rejects corruption, short input and trailing bytes', async () => {
  const broken = Buffer.from(body)
  broken[parts[0][0] + 41] ^= 0x80
  for (const chunks of [[broken], [], [body.subarray(0,-1)], [body, Buffer.alloc(1)], [Buffer.concat([body, Buffer.alloc(1)])]]) {
    await assert.rejects(() => receive(chunks), TypeError)
  }
})
test('cancelling after one frame stops the download without a second pull', async () => {
  let pulls = 0, cancelled
  const upstream = new ReadableStream({
    pull(q) { pulls++; q.enqueue(body.subarray(0, parts[0][0])) },
    cancel(reason) { cancelled = reason }
  }, { highWaterMark: 0 })
  const output = unpack(upstream, parts).getReader()
  assert.deepEqual(Buffer.from((await output.read()).value), data.subarray(0, stride))
  await output.cancel('stop')
  assert.equal(cancelled, 'stop')
  assert.equal(upstream.locked, false)
  assert.equal(pulls, 1)
})
test('a corrupt frame aborts the upstream request', async () => {
  let cancelled = false
  const upstream = new ReadableStream({
    pull(q) { q.enqueue(Buffer.alloc(parts[0][0])) },
    cancel() { cancelled = true }
  }, { highWaterMark: 0 })
  await assert.rejects(unpack(upstream, parts).getReader().read(), TypeError)
  assert.ok(cancelled)
})
test('cancelling while waiting for the rest of a frame releases the upstream reader', async () => {
  let cancel, notify
  const pending = new Promise(resolve => { notify = resolve })
  const upstream = new ReadableStream({
    start(controller) { controller.enqueue(body.subarray(0, 7)) },
    pull() { notify() },
    cancel(reason) { cancel = reason }
  }, { highWaterMark: 0 })
  const reader = unpack(upstream, parts).getReader()
  const read = reader.read()
  await pending
  await reader.cancel('leave')
  assert.deepEqual(await read, { done: true, value: undefined })
  assert.equal(cancel, 'leave')
  assert.equal(upstream.locked, false)
})
test('a failed transfer releases the upstream reader even when cancellation fails', async () => {
  const upstream = new ReadableStream({
    start(controller) { controller.enqueue(Buffer.alloc(parts[0][0])) },
    cancel() { throw new Error('request already died') }
  })
  await assert.rejects(unpack(upstream, parts).getReader().read(), TypeError)
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(upstream.locked, false)
})

test('the progress ring never lights a damaged frame, even with one HTTP chunk', async () => {
  const wire = Buffer.from(body)
  wire[parts[0][0] + 3] ^= 2
  const ready = []
  const flow = unpack(stream([wire]), parts, undefined, (n, total) => ready.push([n, total]))
  await assert.rejects(new Response(flow).arrayBuffer(), TypeError)
  assert.deepEqual(ready, [[1, parts.length]])
})
