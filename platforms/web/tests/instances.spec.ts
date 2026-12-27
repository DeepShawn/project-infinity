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
