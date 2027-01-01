// Playwright diagnostics only. The game and its workers never import this file.
// Run on the already bound terrain VAO with the actual camera and tide uniforms.
// Positive controls are the real draws. A second, write-disabled draw tests the
// complement of each partial tile, without depth, facing or scissor rejection.
export function observeTerrain() {
  const proto = WebGL2RenderingContext.prototype
  const byOffset = new Map(), ranges = []
  let next = 0
  for (let mask=1; mask<16; mask++) {
    const count = 1728 * mask.toString(2).replaceAll('0', '').length
    ranges[mask] = {offset:next, count}
    byOffset.set(next, mask)
    next += count * 2
  }
  if (next !== 110592) throw Error('bad terrain table length')
  // Decode triangle ownership from the complete tile's indices. Check every
  // range, including the duplicate vertices hanging below the four edges.
  const checked = new WeakSet()
  function inspect(gl) {
    const e = gl.ELEMENT_ARRAY_BUFFER
    const buffer = gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING)
    if (buffer && checked.has(buffer)) return
    // wgpu may pad its allocation. Only the first 110,592 bytes belong
    // to the 16 ranges. Never interpret trailing words as triangles.
    if (!buffer || gl.getBufferParameter(e, gl.BUFFER_SIZE) < next) throw Error('short terrain buffer')
    const words = new Uint16Array(next/2)
    gl.getBufferSubData(e,0,words)
    const point = i => {
      const y = Math.floor(i/33), x = i%33
      if (y < 33) return [x,y]
      if (y === 33 || y === 34) return [x,y===33 ? 0 : 32]
      if (y === 35 || y === 36) return [y===35 ? 0 : 32,x]
      throw Error('bad skirt vertex')
    }
    const at = ranges.map(r=>r.offset/2)
    for (let i=ranges[15].offset/2; i<words.length; i+=3) {
      const vertices = Array.from(words.subarray(i,i+3), point)
      const q = (vertices.every(p=>p[0]>=16)?1:0) + (vertices.every(p=>p[1]>=16)?2:0)
      for (let m=1; m<=15; m++) if (m & (1<<q)) {
        for (let j=0; j<3; j++) {
          if (words[at[m]++] !== words[i+j]) throw Error('terrain topology mismatch at mask '+m)
        }
      }
    }
    ranges.forEach(({offset,count},m)=>{
      if (at[m] !== offset/2+count) throw Error('terrain count mismatch at mask '+m)
    })
    checked.add(buffer)
  }

  let active=false, batch=[], failed=null
  const frames=[]
  for (const name of ['drawElements','drawElementsInstanced']) {
    const draw = proto[name]
    proto[name]=function(...args) {
      const [mode,count,type,offset,instances=1] = args
      const mask=byOffset.get(offset)
      if (!active || mode!==this.TRIANGLES || type!==this.UNSIGNED_SHORT ||
          instances!==1 || !mask || count!==ranges[mask].count) return draw.apply(this,args)
      const gl = this, target=gl.ANY_SAMPLES_PASSED
      let submitted=false
      try {
        inspect(gl)
        if (gl.getQuery(target,gl.CURRENT_QUERY)) throw Error('terrain query nested')
        function query(bits) {
          const q = gl.createQuery()
          if (!q) throw Error('missing WebGL query')
          const {offset,count} = ranges[bits]
          gl.beginQuery(target,q)
          try {
            if (bits===mask) submitted=true
            if (name==='drawElements') draw.call(gl,mode,count,type,offset)
            else draw.call(gl,mode,count,type,offset,instances)
          } finally { gl.endQuery(target) }
          return q
        }
        const kept=query(mask)
        let skipped=null
        if (mask!==15) {
          const colour=gl.getParameter(gl.COLOR_WRITEMASK)
          const depth=gl.getParameter(gl.DEPTH_WRITEMASK)
          const enabled=[gl.DEPTH_TEST,gl.CULL_FACE,gl.SCISSOR_TEST,gl.STENCIL_TEST,
            gl.SAMPLE_COVERAGE,gl.SAMPLE_ALPHA_TO_COVERAGE].filter(c=>gl.isEnabled(c))
          try {
            gl.colorMask(false,false,false,false)
            gl.depthMask(false)
            enabled.forEach(c=>gl.disable(c))
            skipped=query(15 ^ mask)
          } finally {
            enabled.forEach(c=>gl.enable(c))
            gl.colorMask(...colour)
            gl.depthMask(depth)
          }
        }
        if (gl.getError()!==gl.NO_ERROR) throw Error('invalid WebGL terrain query')
        batch.push({gl,mask,kept,skipped})
      } catch (e) {
        // Return the error to Playwright after the frame. Throwing through
        // the Wasm borrow could invalidate the rest of the session.
        failed=e
        active=false
        if (!submitted) return draw.apply(gl,args)
      }
    }
  }
  window.terrainCoverage={
    start(){ active=true },
    mark(){ frames.push(batch); batch=[] },
    async finish() {
      active=false
      if(failed)throw failed
      const deadline=performance.now()+30000
      const requests=frames.flat()
      const ready=({gl,kept,skipped})=>[kept,skipped].every(q=>!q||gl.getQueryParameter(q,gl.QUERY_RESULT_AVAILABLE))
      while (!requests.every(ready)) {
        if (performance.now()>deadline) throw Error('terrain coverage timeout')
        await new Promise(resolve=>setTimeout(resolve,16))
      }
      return frames.map(frame=>frame.map(({gl,mask,kept,skipped})=>{
        function hit(q) {
          if (!q) return null
          const value=gl.getQueryParameter(q,gl.QUERY_RESULT)
          gl.deleteQuery(q)
          const error=gl.getError()
          // WebGL exposes ANY_SAMPLES_PASSED as a boolean or a 0/1 integer.
          if (gl.isContextLost() || error!==gl.NO_ERROR || ![true,false,0,1].includes(value)) throw Error('invalid visibility result: '+typeof value+' '+value+' / error '+error)
          return Boolean(value)
        }
        return [mask,hit(kept),hit(skipped)]
      }))
    }
  }
}
