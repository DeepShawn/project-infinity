import { expect, test } from '@playwright/test'
import { Game } from './game'

// Observe commands submitted by wgpu to the real browser. Count a quad
// only if it uses the six vec4 ball attributes, not line or dust geometry.
type Trace = { calls: number[]; sprites: number }
type Seen = Window & { trace: Trace }
test('星团 · 同材质相邻恒星共用一次 WebGL 绘制', async ({ page }, info) => {
  await page.addInitScript(() => {
    const gl = WebGL2RenderingContext.prototype
    const draw = gl.drawArraysInstanced
    const trace: Trace = { calls: [], sprites: 0 }
    ;(window as unknown as Seen).trace = trace
    gl.drawArraysInstanced = function(mode, first, count, instances) {
      draw.call(this, mode, first, count, instances)
      if (count !== 4 || instances < 2 || trace.calls.length >= 20) return
      const stride = this.getVertexAttrib(0, this.VERTEX_ATTRIB_ARRAY_STRIDE)
      if (stride === 16) trace.sprites = Math.max(trace.sprites, instances)
      if (stride === 96 && this.getVertexAttrib(0, this.VERTEX_ATTRIB_ARRAY_DIVISOR) === 1) {
        trace.calls.push(instances)
      }
    }
  })
  const g = await new Game(page, info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:8')
  await expect.poll(async () => (await g.peek()).scene).toBe('swarm')
  const read = () => page.evaluate(() => (window as unknown as Seen).trace)
  // A distant star may be a point sprite. Enter the cluster through
  // the normal camera before measuring the resolved photospheres.
  const far = Number((await g.peek()).lg)
  await page.locator('canvas').first().dispatchEvent('wheel', { deltaY: (Math.log(8) - far * Math.LN10) / .0022 })
  await expect.poll(async () => Number((await g.peek()).lg)).toBeCloseTo(Math.log10(8), 1)
  await page.evaluate(() => { (window as unknown as Seen).trace.calls.length = 0 })
  await expect.poll(async () => Math.max(0, ...(await read()).calls)).toBeGreaterThan(8)
  const state = await g.peek()
  const trace = await read()
  expect(Number(state.bodies)).toBeGreaterThan(100)
  expect(Math.max(...trace.calls)).toBeLessThanOrEqual(300)
  const proof = { far, state, trace, stats: await g.stats() }
  console.log('swarm', JSON.stringify(proof))
  await info.attach('swarm.json', { body: JSON.stringify(proof), contentType: 'application/json' })
  await g.capture('plummer')
  if (info.project.name === 'phone-webgl') {
    // Keep the same 300 objects and vary only the camera. Clear the
    // call log after each gesture, since fast devices can fill it early.
    const size = page.viewportSize()!
    const at: [number,number] = [size.width * .42, size.height * .52]
    const sample = async () => {
      await page.evaluate(() => { (window as unknown as Seen).trace.calls.length = 0 })
      await expect.poll(async () => (await read()).calls.length).toBeGreaterThan(2)
      return { state: await g.peek(), trace: await read() }
    }
    await g.tap('lever')
    await expect.poll(async () => (await g.peek()).lever).toBe(0)
    const before = await sample()
    await g.capture('fixed-cluster')
    await g.spread(at, 46, 139, 180)
    await expect.poll(async () => Number((await g.peek()).lg)).toBeLessThan(Number(before.state.lg) - .16)
    const after = await sample()
    expect(after.state).toMatchObject({
      bodies: before.state.bodies, hash: before.state.hash, tick: before.state.tick, lever: 0,
    })
    expect(Math.max(...after.trace.calls)).toBeGreaterThan(8)
    console.log('touch', JSON.stringify({before, after}))
    await info.attach('pinch.json', { body: JSON.stringify({before, after}), contentType: 'application/json' })
    await g.capture('touch-cluster')
  }
  g.clean()
})

// The mobile lab's real collision recipe. This includes its original camera
// and starting seal. Open as a guest so no other sandbox has warmed the sky.
// The logical cache can be empty while a cubemap is still being painted.
// Observe the actual requests. Ignore the 1×1 placeholder used by the bind group.
// The low tier paints one 128×128 tile at a time and draws 14,000 star quads.
type SkyCommands = { cubes:number[]; tiles:number; stars:number }
type Instrumented = Window & { skyCommands:SkyCommands }
function watchSky(webgpu:boolean) {
  const trace:SkyCommands={ cubes:[],tiles:0,stars:0 }
  ;(window as unknown as Instrumented).skyCommands=trace
  const tile=(width:number,height:number)=>{
    if(width===128 && height===128) trace.tiles++
  }
  const indices=(count:number)=>{ if(count===14_000*6) trace.stars++ }
  if(webgpu){
    type Commands={
      GPUDevice:{prototype:{
        createTexture(d:{size:{width:number;height:number;depthOrArrayLayers?:number}|number[]}):unknown
      }}
      GPURenderPassEncoder:{prototype:{
        setScissorRect(x:number,y:number,w:number,h:number):void
        drawIndexed(n:number,...args:number[]):void
      }}
    }
    const gpu=window as unknown as Commands
    const device=gpu.GPUDevice.prototype
    const pass=gpu.GPURenderPassEncoder.prototype
    const alloc=device.createTexture, scissors=pass.setScissorRect, draw=pass.drawIndexed
    device.createTexture=function(d){
      const texture=alloc.call(this,d)
      const size=d.size
      const [w,h,layers]=Array.isArray(size)?size:[size.width,size.height,size.depthOrArrayLayers]
      if(layers===6 && w===h && w>1) trace.cubes.push(w)
      return texture
    }
    pass.setScissorRect=function(x,y,w,h){scissors.call(this,x,y,w,h);tile(w,h)}
    pass.drawIndexed=function(n,...args){draw.call(this,n,...args);indices(n)}
  }else{
    const gl=WebGL2RenderingContext.prototype
    const alloc=gl.texStorage2D, scissors=gl.scissor
    const draw=gl.drawElements, batch=gl.drawElementsInstanced
    gl.texStorage2D=function(target,levels,format,w,h){
      alloc.call(this,target,levels,format,w,h)
      if(target===this.TEXTURE_CUBE_MAP && w===h && w>1) trace.cubes.push(w)
    }
    gl.scissor=function(x,y,w,h){scissors.call(this,x,y,w,h);tile(w,h)}
    gl.drawElements=function(mode,n,t,offset){draw.call(this,mode,n,t,offset);indices(n)}
    gl.drawElementsInstanced=function(mode,n,t,offset,m){batch.call(this,mode,n,t,offset,m);indices(n)}
  }
}

const clash = '4oieVwFCwDJxyQEcAlNFQUwLALuYjrykvIrWwAFUQUxFsgEDAawCAAUBAvA_BggCAEAOEAAKCAEzBQEB4wgoABABLOA_AAAAoyz-xRdc3L8rBYu7bynMP9w042c597w_1dNJPJyS6z_PLai155MCB2QANAEA'

test('星系相撞 · 保留两团运动粒子，只在进入恒星系后准备天幕 @gpu', async ({ page }, info) => {
  await page.addInitScript(watchSky,info.project.name.includes('webgpu'))
  const g = await new Game(page, info).open('', '#w=' + clash)
  await g.reaches('sandbox')
  await expect.poll(async () => (await g.peek()).scene).toBe('clash')
  const read = () => page.evaluate(() => {
    const game = (window as unknown as { infinity: { game: { stats(): string; peek(): string } } }).infinity.game
    const { galaxies, submitted, width, height, warnings } = JSON.parse(game.stats())
    const { tick, hash, bodies, dust, scene, lever } = JSON.parse(game.peek())
    const draws = (window as unknown as Instrumented).skyCommands
    return { draws, galaxies, submitted, width, height, warnings, tick, hash, bodies, dust, scene, lever, at: performance.now() }
  })
  const first = await read()
  await expect.poll(async () => (await read()).submitted).toBeGreaterThan(first.submitted + 5)
  const moving = await read()
  expect(moving.tick).toBeGreaterThan(first.tick)
  expect(moving.hash).not.toBe(first.hash)
  await g.tap('lever')
  await expect.poll(async () => (await read()).lever).toBe(0)
  const paused = await read()
  await g.capture('intergalactic')
  await page.evaluate(() => (window as unknown as { infinity: { game: { memory_warning(): void } } }).infinity.game.memory_warning())
  await expect.poll(async () => (await read()).submitted).toBeGreaterThan(paused.submitted + 3)
  const restored = await read()
  await info.attach('collision.json', { body: JSON.stringify({ first, moving, paused, restored }), contentType: 'application/json' })
  for (const q of [first, moving, paused, restored]) {
    expect(q).toMatchObject({ galaxies: 0, bodies: 2, dust: 300, scene: 'clash' })
    expect(q.draws).toEqual({ cubes: [], tiles: 0, stars: 0 })
  }
  expect(restored).toMatchObject({ warnings: paused.warnings + 1, lever: 0, tick: paused.tick, hash: paused.hash })
  await g.tap('menu')
  await g.tap('tab:0')
  await g.tap('scene:2')
  await expect.poll(async () => (await read()).scene).toBe('eight')
  await expect.poll(async () => (await read()).galaxies).toBe(1)
  // A positive control guards against broken instrumentation.
  await expect.poll(async () => (await read()).draws.stars).toBeGreaterThan(0)
  const home = await read()
  expect(home.draws.cubes).toContain(256)
  expect(home.draws.tiles).toBeGreaterThanOrEqual(4)
  console.log('Sky requests', JSON.stringify({ first, moving, paused, restored, home }))
  await info.attach('home-sky.json',{ body:JSON.stringify(home),contentType:'application/json' })
  await g.capture('visible-sky')
  g.clean()
})
