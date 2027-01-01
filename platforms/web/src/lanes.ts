// A reversible byte filter. It makes runs of repeated local indices easier
// for Zstandard to find. No Wasm execution, validation or code rewriting.
export const slab = 128 * 1024
export const wasm = [0, 97, 115, 109, 1, 0, 0, 0]
export const lanes = [73, 78, 70, 76, 1, 0, 0, 0] // INFL, format 1

// This is a byte grammar, deliberately independent of Wasm validity.
// Unknown bytes consume just themselves. 1 and 2 skip variable-length
// operands, 4 and 8 skip literals. 3 takes a local number from the right.
const kind = new Uint8Array(256)
for (const k of [2,3,4,12,13,14,16,18,63,64,65,66,210]) kind[k]=1
kind[17]=kind[19]=2
kind.fill(2,40,63)
kind[67]=4
kind[68]=8
kind.fill(3,32,35)

export function separate(input: Uint8Array, out: Uint8Array) {
  let left=0, right=input.length
  for (let i=0; i<input.length;) {
    const op=input[i++], k=kind[op]
    out[left++]=op
    if (!k) continue
    if (k===3) {
      // The last token may end partway through an operand.
      while (i<input.length) {
        const v=input[i++]
        out[--right]=v
        if (v<128) break
      }
    } else {
      const start=i
      if (k>3) i=Math.min(input.length,i+k)
      else for (let j=0;j<k;j++) while (i<input.length && input[i++]>=128) {}
      for (let j=start;j<i;j++) out[left++]=input[j]
    }
  }
}

function join(input: Uint8Array, out: Uint8Array) {
  let left=0, right=input.length, i=0
  while (left<right) {
    const op=input[left++], k=kind[op]
    out[i++]=op
    if (!k) continue
    if (k===3) {
      while (left<right) {
        const v=input[--right]
        out[i++]=v
        if (v<128) break
      }
    } else if (k>3) {
      const end=Math.min(right,left+k)
      while (left<end) out[i++]=input[left++]
    } else {
      for (let j=0;j<k;j++) {
        while (left<right) {
          const v=input[left++]
          out[i++]=v
          if (v<128) break
        }
      }
    }
  }
}

// Mask bits 0 and 1 correspond to the two possible full slabs in a group.
// Bit 2 restores the signature of the unfiltered first block. The mask is
// supplied by the build manifest. Nothing in the download sizes a buffer.
export function restorer() {
  let scratch: Uint8Array | undefined
  return (plain: Uint8Array, mask: number, first: boolean) => {
    if (!Number.isInteger(mask) || mask<1 || mask>4 || (first ? mask!==4 : mask===4))
      throw new TypeError('引擎分列标记异常')
    if (first) {
      if (lanes.some((b,i)=>plain[i]!==b)) throw new TypeError('引擎分列版本异常')
      plain.set(wasm)
    }
    if ((mask & 2) ? plain.length < 2 * slab : (mask & 1) && plain.length < slab)
      throw new TypeError('引擎分列长度异常')
    for (let i=0;i<2;i++) {
      if (!(mask & (1<<i))) continue
      const at=i*slab
      scratch ??= new Uint8Array(slab)
      const view=plain.subarray(at,at+slab)
      scratch.set(view)
      join(scratch,view)
    }
  }
}
