import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Documents, fileBlock, fileLimit } from './src/documents.ts'

function target() {
  return {
    at: 'home', calls: [], events: [],
    screen() { return this.at },
    begin_file(size) { this.calls.push(size);this.n=0;return true },
    file_part(bytes) {
      this.calls.push(bytes.length)
      for(let i=0;i<bytes.length;++i) if (bytes[i]!==((i+this.n)&255)) return false
      this.n+=bytes.length
      return true
    },
    end_file(name,ok) { this.events.push([name,ok,this.n]);this.n=undefined },
    discard_file() { this.events.push('discard');this.n=undefined },
  }
}
function document(length,name='潮汐.infinity') {
  return new File([Uint8Array.from({length},(_,i)=>i&255)],name)
}

test('import never asks a file for the entire document',async()=>{
  const g=target(), file=document(fileBlock*2+7)
  file.arrayBuffer=()=>{throw Error('unexpected full read')}
  await new Documents().open(g,file)
  assert.deepEqual(g.calls,[file.size,fileBlock,fileBlock,7])
  assert.deepEqual(g.events,[[file.name,true,file.size]])
})
test('reject oversized files before reading or allocating, including wrapping lengths',async()=>{
  const g=target()
  let ran=false
  for(const size of [0,-1,NaN,fileLimit+1,2**32+123]){
    await new Documents().open(g,{name:'a',size,slice(){ran=true}})
  }
  assert.equal(ran,false)
  assert.deepEqual(g.calls,[])
  assert.deepEqual(g.events,Array(5).fill(['a',false,undefined]))
})
test('short slice and memory pressure end the transfer without publishing a prefix', async()=>{
  for(const short of [true,false]) {
    const g=target(), f=document(fileBlock+13)
    if(short) f.slice=(a,b)=>File.prototype.slice.call(f,a,b-(a?1:0))
    else g.file_part=()=>false
    await new Documents().open(g,f)
    assert.deepEqual(g.events,[[f.name,false,short?fileBlock:0]])
  }
})
test('an outdated provider cannot append to a later selection or publish into a different screen',async()=>{
  for(const replace of [true,false]){
    const g=target(), r=new Documents()
    let resume
    const blocked=r.open(g,{name:'old',size:1,slice(){return {arrayBuffer(){return new Promise(resolve=>{resume=resolve})}}}})
    if(replace) await r.open(g,document(49,'new'))
    else g.at='studio'
    resume(new ArrayBuffer(1))
    await blocked
    assert.deepEqual(g.events,replace?[['new',true,49]]:['discard'])
    assert.deepEqual(g.calls,replace?[1,49,49]:[1])
  }
})

function stalled(block = 1) {
  let release
  const ready = Promise.withResolvers()
  const file = document(block * fileBlock + 1, 'late.infinity')
  const original = file.slice.bind(file)
  file.slice = (a,b) => {
    const part = original(a,b)
    if (a === block * fileBlock) {
      const get = part.arrayBuffer.bind(part)
      part.arrayBuffer = async () => {
        const bytes = await get()
        await new Promise(resume => { release = resume; ready.resolve() })
        return bytes
      }
    }
    return part
  }
  return { file, paused: ready.promise, resume: () => release() }
}

test('a close or a second picker releases the first buffer even if the provider never returns',async()=>{
  for (const again of [false,true]) {
    const g=target(), docs=new Documents(), old=stalled()
    const pending=docs.picker(g)(old.file)
    await old.paused
    assert.equal(g.n,fileBlock)
    if (again) docs.picker(g)
    else { docs.cancel(); docs.cancel() }
    // Even when the user closes and reopens the inbox on the same home
    // screen, the old selection must have become invalid immediately.
    await Promise.resolve()
    assert.deepEqual(g.events,['discard'])
    assert.equal(g.n,undefined)
    old.resume()
    await pending
    assert.deepEqual(g.calls,[fileBlock+1,fileBlock])
    assert.deepEqual(g.events,['discard'])
  }
})
test('the delayed system chooser belongs to the visit which launched it', async()=>{
  const g=target(), docs=new Documents()
  const previous=docs.picker(g)
  docs.cancel()
  await previous(document(7))
  const current=docs.picker(g)
  await previous(document(8))
  await current(document(51,'new'))
  await current(document(52))
  assert.deepEqual(g.calls,[51,51])
  assert.deepEqual(g.events,[['new',true,51]])
})
test('a queued release cannot free the new buffer, even before the next microtask',async()=>{
  const g=target(), docs=new Documents(), old=stalled(), next=stalled(0)
  const a=docs.open(g,old.file)
  await old.paused
  const b=docs.picker(g)(next.file)
  await next.paused
  old.resume()
  await a
  assert.deepEqual(g.events,[])
  assert.equal(g.n,0)
  next.resume()
  await b
  assert.deepEqual(g.events,[[next.file.name,true,1]])
})
test('the maximum file crosses in 256 fixed blocks and has one end event', async()=>{
  let total=0,blocks=0,ended=0,offset=0
  const g=target()
  g.file_part=bytes=>{
    assert.equal(bytes.length,fileBlock)
    assert.equal(bytes[0],blocks++)
    total+=bytes.length
    return true
  }
  g.end_file=(name,ok)=>{assert.equal(name,'limit');assert.equal(ok,true);ended++}
  await new Documents().open(g,{
    size:fileLimit, name:'limit',
    slice(a,b) {
      assert.equal(a,offset)
      assert.equal(b-a,fileBlock)
      offset=b
      const part=new Uint8Array(fileBlock)
      part[0]=a/fileBlock
      return {async arrayBuffer(){return part.buffer}}
    },
  })
  assert.equal(total,fileLimit)
  assert.equal(blocks,256)
  assert.equal(ended,1)
})
