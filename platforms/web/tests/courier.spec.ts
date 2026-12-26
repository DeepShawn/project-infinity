import { expect, test } from '@playwright/test'
import { Game } from './game'

test('落星信差的图章、触控和安全区 @layout @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await g.tap('letter')
  await g.reaches('letter')
  expect(await g.peek()).toMatchObject({ stage: 0, joules: 0, sealed: false })
  const { width, height } = page.viewportSize()!
  for (const name of ['back', 'send-star']) {
    const q = await g.spot(name)
    expect(q.x).toBeGreaterThanOrEqual(0)
    expect(q.y).toBeGreaterThanOrEqual(0)
    expect(q.x + q.w).toBeLessThanOrEqual(width)
    expect(q.y + q.h).toBeLessThanOrEqual(height)
  }
  await page.screenshot({ path: info.outputPath('letter.png') })
  await g.tap('back')
  await g.reaches('home')
  g.clean()
})

test.describe('落星信差', () => {
  test.use({ viewport: { width: 320, height: 568 } })
  test('接取碰撞、改变一座城、切换历史、在 W+ 送达原图，全程触控 @expedition', async ({ page, browserName }, info) => {
    test.skip(browserName !== 'chromium', '使用 Chromium 的触摸事件协议移动和长按')
    test.slow()
    const g = await new Game(page, info).open()
    await g.tap('letter')
    await g.tap('send-star')
    await g.reaches('sandbox')
    expect((await g.peek()).scene).toBe('moon')
    await g.spot('collect')
    await page.screenshot({ path: info.outputPath('impact.png') })
    await g.tap('collect')
    await g.reaches('letter')
    const initial = await g.peek()
    expect(initial).toMatchObject({ stage: 1, sealed: false })
    // The native lab observed the unmodified two-body collision on tick
    // 250, regardless of how the renderer batches the 60 Hz simulation.
    expect(Number(initial.joules) / 1e31).toBeCloseTo(3.50717111602891, 5)
    await page.screenshot({ path: info.outputPath('filters.png') })
    // Each layer transmits one tenth. Use measured energy to choose a dose.
    const target = Math.floor(Math.log10(Number(initial.joules))) - 20
    const extra = target - Number(initial.filters)
    for (let i = 0; i < Math.abs(extra); i++) await g.tap(extra > 0 ? 'add-layer' : 'remove-layer')
    await expect.poll(async () => (await g.peek()).filters).toBe(target)
    await g.tap('send-star')
    await g.reaches('explore')
    const post = await g.spot('deliver')
    const at: [number, number] = [post.x + post.w / 2, post.y + post.h / 2]
    const landing = await g.frames()
    await expect.poll(() => g.frames(), { timeout: 45_000 }).toBeGreaterThan(landing + 20)
    await page.screenshot({ path: info.outputPath('unbroken.png') })
    type Local = { homes: number; ruins: number }
    const street = async () => ((await g.peek()).folk as unknown as { local: Local }).local
    const was = await street()
    expect(was.homes).toBeGreaterThan(0)
    const scale = (await g.peek()).lg
    await g.spread([164, 223], 112, 26)
    await g.tap('plaza')
    await g.spot('deliver')
    expect(await g.peek()).toMatchObject({ feet: true, solid: true, lg: scale })
    await page.touchscreen.tap(...at)
    expect(await street()).toMatchObject({ homes: was.homes, ruins: was.ruins })
    await g.drag(at, at, 2100)
    await g.spot('compare')
    await expect.poll(async () => (await street()).ruins).toBeGreaterThan(was.ruins)
    const now = await street()
    expect(now.homes).toBeGreaterThanOrEqual(was.homes * 0.8)
    await page.screenshot({ path: info.outputPath('starfall.png') })
    await g.tap('compare')
    await expect.poll(async () => (await street()).homes).toBe(was.homes)
    await g.tap('accept-print')
    await g.reaches('letter')
    expect(await g.peek()).toMatchObject({ stage: 2, sealed: false, before: was.homes, after: now.homes })
    await page.screenshot({ path: info.outputPath('way.png') })
    await g.tap('send-star')
    await g.reaches('chamber')
    await g.tap('pause')
    await g.tap('m4')
    await g.reaches('letter')
    expect(await g.peek()).toMatchObject({ stage: 2, sealed: false })
    await page.reload()
    await page.waitForFunction(() => ((window as unknown as { infinity?: { frames: number } }).infinity?.frames ?? 0) > 2)
    await g.tap('letter')
    await g.reaches('letter')
    expect(await g.peek()).toMatchObject({ stage: 2, sealed: false, filters: target })
    await g.tap('send-star')
    await g.reaches('chamber')
    await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(30)
    await g.tap('dial')
    await expect.poll(async () => Math.abs(Number((await g.peek()).hidden))).toBeLessThan(0.01)
    // Drive the same on-screen stick as a player. No simulation or UI state is set.
    const touch = await page.context().newCDPSession(page)
    const move = async (dx: number, dy: number, arrived: (s: Awaited<ReturnType<Game['peek']>>) => boolean) => {
      const point = (x: number, y: number) => [{ x, y, id: 2 }]
      await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: point(53, 385) })
      // Establish a stationary origin after the finger has actually landed.
      // CDP can take many simulation ticks to deliver touchStart.
      const initial = await g.peek()
      const trace = [initial]
      let last = Number(initial.tick)
      await touch.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: point(53 + dx, 385 + dy) })
      try {
        // A slow software renderer may take many seconds to display even a
        // few ticks. Bound the path by actual simulation time and explicitly
        // reject a stalled clock, a blocked movement or overshooting the goal.
        while (true) {
          let seen=initial
          await expect.poll(async () => {
            seen=await g.peek()
            return arrived(seen) || Number(seen.tick)-last>=18
          }, { intervals: [40, 60, 80], timeout: 12_000, message:'摇杆移动期间房间时钟停滞' }).toBe(true)
          trace.push(seen)
          expect(Number(seen.tick)-Number(initial.tick),'所用模拟拍数').toBeLessThan(245)
          if(arrived(seen)) break
          const axis=dx?'w':'z'
          const forward = axis==='w' ? Math.sign(dx) : Math.sign(dy)
          expect(forward*(Number(seen[axis])-Number(trace.at(-2)![axis])),'角色前进距离').toBeGreaterThan(0.01)
          last=Number(seen.tick)
        }
      } finally {
        await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
        const released=await g.frames()
        await expect.poll(()=>g.frames()).toBeGreaterThan(released+1)
        trace.push(await g.peek())
        await info.attach(dx?'W 方向':'前进方向',{body:JSON.stringify(trace),contentType:'application/json'})
      }
    }
    // The renderer can keep moving while the lift is in transit. Use the
    // same small reverse thumb adjustment a player can make after coasting.
    await move(17, 0, s => Number(s.w) >= 2.48)
    for(let attempt=0;attempt<3;attempt++){
      const error=2.8-Number((await g.peek()).w)
      if(Math.abs(error)<0.4) break
      const dir=Math.sign(error)
      await move(dir*(Math.abs(error)>1?12:9),0,s=>dir*(2.8-Number(s.w))<0.12)
    }
    expect(Math.abs(Number((await g.peek()).w)-2.8)).toBeLessThan(0.48)
    await page.screenshot({ path: info.outputPath('across.png') })
    await move(0, -43, s => Boolean(s.done))
    await g.tap('next')
    await g.reaches('letter')
    expect(await g.peek()).toMatchObject({ stage: 3, sealed: true })
    await page.screenshot({ path: info.outputPath('stamp.png') })
    const kept = await page.evaluate(() => {
      const s = (window as unknown as { infinity: { store: { get(key: string): Uint8Array | undefined } } }).infinity.store
      return ['courier', 'sandbox', 'explore', 'annals', 'visit', 'draft1'].map((key) => !!s.get(key))
    })
    expect(kept).toEqual([true, false, false, false, false, false])
    await g.tap('walk-again')
    await g.reaches('chamber')
    await g.tap('pause')
    await g.tap('m4')
    await g.reaches('letter')
    expect(await g.peek()).toMatchObject({ stage: 3, sealed: true })
    await g.tap('send-star')
    await g.reaches('studio')
    expect(await g.peek()).toMatchObject({ slot: 0, valid: true, four: true, solved: false })
    g.clean()
  })
})
