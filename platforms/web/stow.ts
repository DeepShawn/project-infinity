// Only whole 128 KiB blocks inside the code section are filtered.
// In particular the module header and each section length stay readable.
// The data segment (fonts, shaders, etc.) is passed through verbatim.
import { crc32 } from 'node:zlib'
import { lanes, restorer, separate, slab, wasm } from './src/lanes.ts'
import { pack } from './pack.ts'
import type { Part } from './src/parcels.ts'

function codeRange(bytes: Uint8Array) {
  for (let p=8;p<bytes.length;) {
    const id=bytes[p++]
    let shift=0, size=0
    for (;;) {
      if (p>=bytes.length || shift>28) throw Error('Wasm 段长度异常')
      const v=bytes[p++]
      size+=(v&127) * 2**shift
      if (shift===28 && v>15) throw Error('Wasm 段长度异常')
      if (v<128) break
      shift+=7
    }
    if (size>bytes.length-p) throw Error('Wasm 段越界')
    if (id===10) return [Math.ceil(p/slab)*slab,Math.floor((p+size)/slab)*slab] as const
    p+=size
  }
  return [0,0] as const
}

export function packEngine(module: Uint8Array, level=19) {
  if (wasm.some((v,i)=>module[i]!==v)) throw Error('Wasm 文件头异常')
  const [start,stop]=codeRange(module)
  if (start>=stop) return pack(module,level)
  const work=new Uint8Array(module)
  work.set(lanes)
  for (let p=start;p<stop;p+=slab)
    separate(module.subarray(p,p+slab),work.subarray(p,p+slab))
  const {body,parts: groups}=pack(work,level)
  const parts: Part[]=[]
  let p=0
  for (const [bytes,size,crc,expanded] of groups) {
    // Zstandard is free to introduce short compressed blocks. Use the
    // ordinary layout if a future compressor splits a slab across groups.
    if (p%slab || (p+size<module.length && size%slab) || (!p && size!==slab))
      return pack(module,level)
    let mask=p===0?4:0
    for (let i=0;i<2;i++) {
      const pos=p+i*slab
      if (pos>=start && pos<stop && pos<p+size) mask|=1<<i
    }
    if (mask) parts.push([bytes,size,crc,crc32(module.subarray(p,p+size)),mask])
    else parts.push([bytes,size,crc,expanded])
    p+=size
  }
  return {body,parts}
}

// For independent file checks after standard Zstd decompression. Do not
// need the Vite-generated parts or access to the original Wasm to restore it.
export function moduleBytes<T extends Uint8Array>(data: T) {
  if (wasm.every((v,i)=>data[i]===v)) return data
  const restore=restorer()
  restore(data,4,true)
  const [start,stop]=codeRange(data)
  if (start>=stop) throw Error('分列模块没有完整代码块')
  for (let p=start;p<stop;p+=slab) restore(data.subarray(p,p+slab),1,false)
  return data
}
