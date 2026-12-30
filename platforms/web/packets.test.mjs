import { tail } from './src/range.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { zstdDecompressSync } from 'node:zlib'
import { pack, first as stride } from './pack.ts'
import { frameHeader, reader, unpack } from './src/parcels.ts'

const data = Buffer.alloc(stride * 3 + 11)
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

test('share one bounded history and retain short retry groups, including RLE', async () => {
  const large = Buffer.alloc(4 * 1024 * 1024 + 13, 31)
  const {body, parts} = pack(large)
  assert.equal(body[5], 80)
  assert.deepEqual(parts.map(p => p[1]),
    [128,...Array(15).fill(256),128+13/1024].map(q => q*1024))
  assert.deepEqual(zstdDecompressSync(body),large)
  const result = await new Response(unpack(stream([body]),parts)).arrayBuffer()
  assert.deepEqual(Buffer.from(result),large)
})

test('reject an oversized history or a foreign envelope before passing it to the inflater', () => {
  const prefix = [40,181,47,253]
  for (const fields of [[128,81],[128,255],[160,1,0,16,0],[224,1,0,0,0,0,0,0,0],[129,80],[132,80],[128]]) {
    assert.throws(()=>frameHeader(Uint8Array.from([...prefix,...fields,0,0,0])),TypeError)
  }
})

test('catch a damaged expanded group before the downstream reader sees it', async()=>{
  const forged = parts.map(p=>p.slice())
  forged[1][3] ^= 1
  const seen=[]
  const flow=unpack(stream([body]),forged,undefined,n=>seen.push(n))
  await assert.rejects(new Response(flow).arrayBuffer(),TypeError)
  assert.deepEqual(seen,[1])
})

test('start a clean dictionary after a restart and reject a missing prefix', async()=>{
  const read = reader()
  const chunks=[]
  let offset=0
  for (const [i, [length, raw]] of parts.entries()) {
    chunks.push({packed:body.subarray(offset, offset+=length), raw, first:i===0, last:i===parts.length-1})
  }
  assert.throws(()=>read(chunks[1]),TypeError)
  assert.deepEqual(Buffer.from(read(chunks[0])),data.subarray(0, stride))
  assert.deepEqual(Buffer.concat(chunks.map(read)),data)
  assert.throws(()=>read(chunks[1]),TypeError)
  assert.deepEqual(Buffer.concat(chunks.map(read)),data)
})

test('replace a torn frame at the last verified byte, keeping the stream and its progress', async()=>{
  const offset=parts[0][0]
  for(const cut of [offset,offset+1,offset+parts[1][0]-1,body.length-1]){
    for(const failed of [false,true]){
      let issued=false
      const source=new ReadableStream({
        pull(q){
          if(!issued){ issued=true; q.enqueue(body.subarray(0,cut)); return }
          if(failed)q.error(new TypeError('reset'))
          else q.close()
        }
      },{highWaterMark:0})
      const ready=[],progress=[],ranges=[]
      const incoming=unpack(source, parts, f=>progress.push(f), n=>ready.push(n),async(at,total)=>{
        assert.equal(total,body.length)
        ranges.push(at)
        return stream([body.subarray(at,at+3),body.subarray(at+3)])
      })
      const restored=Buffer.from(await new Response(incoming).arrayBuffer())
      assert.deepEqual(restored,data)
      assert.deepEqual(ranges,[cut>=offset+parts[1][0]?offset+parts[1][0]:offset])
      assert.deepEqual(ready,[1,2,3])
      assert(progress.every((p,i)=>p>=0 && p<=.9 && (!i||p>=progress[i-1])))
      assert.equal(progress.at(-1),.9)
      assert.equal(source.locked,false)
    }
  }
})

test('never resume corruption, excess bytes or a transfer without a committed frame', async()=>{
  const broken=Buffer.from(body)
  broken[parts[0][0]+8]^=1
  for(const payload of [broken,body.subarray(0,7),Buffer.concat([body,Buffer.alloc(1)])]){
    let calls=0
    const r=unpack(stream([payload]),parts,undefined,undefined,async()=>{calls++;throw Error()})
    await assert.rejects(new Response(r).arrayBuffer(),TypeError)
    assert.equal(calls,0)
  }
})

test('a second cutoff ends recovery and releases both streams', async()=>{
  const first=stream([body.subarray(0,parts[0][0]+20)])
  const second=stream([body.subarray(parts[0][0],body.length-5)])
  let calls=0
  const r=unpack(first,parts,undefined,undefined,async()=>{calls++;return second})
  await assert.rejects(new Response(r).arrayBuffer(),TypeError)
  assert.equal(calls,1)
  await new Promise(resolve=>setImmediate(resolve))
  assert.equal(first.locked||second.locked,false)
})

test('cancel while reconnecting aborts the HTTP request, even if a late response arrives',async()=>{
  const first=stream([body.subarray(0,parts[0][0])])
  let signalled,open,respond,cancelled
  const pending=new Promise(resolve=>{open=resolve})
  const late=new Promise(resolve=>{respond=resolve})
  const second=new ReadableStream({cancel(){cancelled=true}})
  const r=unpack(first,parts,undefined,undefined,async(_,__,signal)=>{
    signalled=signal
    open()
    return late
  }).getReader()
  await r.read()
  const blocked=r.read()
  await pending
  await r.cancel('tab closed')
  assert(signalled.aborted)
  respond(second)
  assert((await blocked).done)
  await new Promise(resolve=>setImmediate(resolve))
  assert.equal(cancelled,true)
  assert.equal(first.locked||second.locked,false)
})

test('a transferred decode must have the declared size',async()=>{
  const r=unpack(stream([body]),parts,undefined,undefined,undefined,async(_,raw)=>new Uint8Array(raw-1))
  await assert.rejects(new Response(r).arrayBuffer(),TypeError)
})

test('accept only the exact suffix of the original representation',async()=>{
  const valid={'Content-Range':'bytes 2-8/9','Content-Length':'7'}
  for(const [status,headers] of [
    [200,valid],[206,{}],[206,{...valid,'Content-Length':'8'}],
    [206,{...valid,'Content-Encoding':'gzip'}],
    ...['bytes 3-8/9','bytes 2-7/9','bytes 2-8/10','bytes 2-8/*','bytes */9','bytes 2-8/9,2-8/9']
      .map(range=>[206,{'Content-Range':range}])
  ]){
    let dropped=false
    const response=new Response(new ReadableStream({cancel(){dropped=true}}),{status,headers})
    await assert.rejects(tail(response,2,9),TypeError)
    assert.equal(dropped,true)
  }
  const r=new Response(Uint8Array.of(2,3,4,5,6,7,8),{status:206,headers:valid})
  assert.strictEqual(await tail(r,2,9),r.body)
})
