// Compare cuts on one real, optimised module. Results vary with CPU load.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'
import { constants as c, zstdCompressSync, zstdDecompressSync } from 'node:zlib'
import { unpack } from '../platforms/web/src/parcels.ts'
import { pack } from '../platforms/web/pack.ts'
import { crc32 } from 'node:zlib'
import { createRequire } from 'node:module'
const {decompress}=createRequire(new URL('../platforms/web/package.json',import.meta.url))('fzstd')
const independent=async(frame,length)=>decompress(frame,new Uint8Array(length))

const wasm=readFileSync(process.argv[2])
assert(WebAssembly.validate(wasm))
const result={node:process.version,zstd:process.versions.zstd,
  sha:createHash('sha256').update(wasm).digest('hex'),bytes:wasm.length,cases:[]}
function encode(start,cap,level){
  const wire=[],parts=[]
  for(let i=0;i<wasm.length;){
    const plain=wasm.subarray(i,i+1024*Math.min(cap,start*2**wire.length))
    const frame=zstdCompressSync(plain,{params:{[c.ZSTD_c_compressionLevel]:level}})
    wire.push(frame)
    parts.push([frame.length,plain.length,crc32(frame),crc32(plain)])
    i+=plain.length
  }
  return {body:Buffer.concat(wire),parts}
}
const metrics=(a,p)=>+a.toSorted((a,b)=>a-b)[Math.ceil(a.length*p)-1].toFixed(2)
const choices=[[256,256,16],[128,512,19],[128,768,19],[128,1024,19],[128,1536,20],[128,2048,21],[128,256,19,true]]
for(const [start,cap,level,rolling=false] of choices){
  const {body,parts}=rolling?pack(wasm):encode(start,cap,level)
  assert.deepEqual(zstdDecompressSync(body),wasm)
  const times=[],totals=[]
  // Ignore the first run, retain five full decodes per profile.
  for(let trial=0;trial<=5;trial++){
    const reader=unpack(new Response(body).body,parts,undefined,undefined,undefined,rolling?undefined:independent).getReader()
    let n=0
    const clock=performance.now()
    for(;;){
      const now=performance.now()
      const {value,done}=await reader.read()
      if(done)break
      if(trial)times.push(performance.now()-now)
      assert.equal(Buffer.compare(value,wasm.subarray(n,n+value.length)),0)
      n+=value.length
    }
    assert.equal(n,wasm.length)
    if(trial)totals.push(performance.now()-clock)
  }
  const lengths=parts.map(p=>p[0])
  const scratch=Math.max(...parts.map(p=>p[0]+p[1]))
  // Uniform interruption in compressed bytes. Resume at the last frame.
  const overlap=lengths.reduce((a,b)=>a+b*(b-1)/2,0)/body.length
  const sample={start,cap,level,rolling,frames:parts.length,wire:body.length,first:lengths[0],max:Math.max(...lengths),
    overlap:Math.round(overlap),scratch,medianMs:metrics(totals,.5),p95FrameMs:metrics(times,.95),maxFrameMs:metrics(times,1)}
  result.cases.push(sample)
  console.error(JSON.stringify(sample))
}
result.actual=result.cases.at(-1).wire
console.log(JSON.stringify(result,null,2))
