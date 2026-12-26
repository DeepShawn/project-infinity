import { expect, test } from '@playwright/test'
import { Game } from './game'

type Shared = { shared?: string; infinity?: { game: { peek(): string } } }

test.describe('沙盒的时间', () => {
// Drawn by a processor and not by a graphics card: the smaller the picture, the sooner time passes.
test.use({ viewport: { width: 300, height: 540 } })
test('沙盒：倒回去改变过去，历史就分岔 @gpu', async ({ page, browserName }, info) => {
  const g = await new Game(page, info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:2')
  await expect.poll(async () => (await g.peek()).scene).toBe('eight')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(50)
  const [dark, middle, bright] = await g.shades()
  expect(dark).toBeGreaterThan(0.4)
  expect(middle + bright).toBeGreaterThan(0.005)
  if (browserName !== 'chromium') return // Fingers that stay down come from Chromium's debugging protocol.
  // The lever of time, pulled down: everything runs backwards.
  const l = await g.spot('lever')
  const x = l.x + l.w * 0.45
  await g.drag([x, l.y + l.h * 0.33], [x, l.y + l.h * 0.72], 700)
  const a = await g.peek()
  expect(Number(a.lever)).toBeLessThan(0)
  await expect.poll(async () => Number((await g.peek()).tick)).toBeLessThan(Number(a.end) - 20)
  const b = await g.peek()
  expect([b.bodies, b.lines]).toEqual([3, 1])
  // A fourth sun in the past. The future that was is still there, as another line.
  await g.tap('tool:0')
  const { width, height } = page.viewportSize()!
  await page.touchscreen.tap(width * 0.3, height * 0.3)
  await expect.poll(async () => (await g.peek()).lines).toBe(2)
  const c = await g.peek()
  expect([c.bodies, c.active, c.twin]).toEqual([4, 1, 0])
  await g.tap('menu')
  await page.waitForTimeout(400)
  await g.tap('tab:2')
  await g.tap('line:0')
  await expect.poll(async () => (await g.peek()).active).toBe(0)
  expect((await g.peek()).bodies).toBe(3)
  g.clean()
})

test('沙盒：一条链接装下一整段历史，在别处逐位重演', async ({ page, context }, info) => {
  await context.addInitScript(() => { Object.defineProperty(navigator, 'share', { value: async (d: { url: string }) => { (window as Shared).shared = d.url } }) })
  const g = await new Game(page, info).open()
  await g.tap('table')
  await g.tap('scene:4')
  await expect.poll(async () => (await g.peek()).scene).toBe('feast')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(30)
  await g.tap('tool:5')
  const { width, height } = page.viewportSize()!
  await page.touchscreen.tap(width * 0.7, height * 0.35)
  await expect.poll(async () => Number((await g.peek()).bodies)).toBeGreaterThan(2)
  await g.tap('tool:5')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(60)
  const l = await g.spot('lever')
  await page.touchscreen.tap(l.x + l.w * 0.45, l.y + l.h * 0.5)
  await expect.poll(async () => (await g.peek()).lever).toBe(0)
  const end = await g.peek()
  await g.tap('menu')
  await page.waitForTimeout(400)
  await g.tap('tab:2')
  await g.tap('share')
  await expect.poll(() => page.evaluate(() => (window as Shared).shared ?? '')).toContain('#w=')
  const url = await page.evaluate(() => (window as Shared).shared!)
  expect(url.length).toBeLessThan(2500)
  // Somewhere else, someone opens it: tens of thousands of steps later every bit is the same.
  const other = await context.newPage()
  const h = new Game(other, info)
  await h.open('', url.slice(url.indexOf('#')))
  await h.reaches('sandbox')
  expect(Number((await h.peek()).end)).toBe(Number(end.tick))
  // The link carries a fingerprint of its last moment, and the receiver's engine compares the two.
  await expect.poll(async () => (await h.peek()).proof, { timeout: 60_000 }).toBe(true)
  g.clean()
  h.clean()
})
})

type Ruled = { law: { name: string; seconds: number; broken: boolean } | null; desk: { words: number; gaps: boolean; fault: number | null; lines: number } | null; over: boolean | null }

test.describe('律文', () => {
test.use({ viewport: { width: 300, height: 540 } })
test('律文：范例能玩也能分享 @gpu', async ({ page }, info) => {
  await page.addInitScript(() => { Object.defineProperty(navigator, 'share', { value: async (d: { url: string }) => { (window as Shared).shared = d.url } }) })
  const g = await new Game(page, info).open()
  const now = async () => (await g.peek()) as unknown as Ruled
  await g.tap('table')
  await g.reaches('sandbox')
  await page.waitForTimeout(400)
  await g.tap('tab:3')
  await g.tap('page:0')
  await expect.poll(async () => (await now()).law?.name).toBe('引力高尔夫')
  await expect.poll(async () => (await now()).law?.seconds ?? 0).toBeGreaterThan(0.3)
  expect((await now()).law!.broken).toBe(false)
  // The desk opens on the text of what is running.
  await g.tap('write')
  await expect.poll(async () => (await now()).desk?.lines ?? 0).toBeGreaterThan(40)
  expect((await now()).desk).toMatchObject({ gaps: false, fault: null })
  await g.tap('desk-share')
  await expect.poll(() => page.evaluate(() => (window as Shared).shared ?? '')).toContain('#w=')
  expect((await page.evaluate(() => (window as Shared).shared!)).length).toBeLessThan(4500)
  g.clean()
})

test('律文：改一个数，整段历史重活一遍；撤回，逐位回到原样 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  const now = async () => (await g.peek()) as unknown as Ruled & { bodies: number; hash: string; tick: number; lever: number }
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('tab:3')
  await g.tap('page:3')
  await expect.poll(async () => (await now()).law?.name).toBe('弹簧宇宙')
  await expect.poll(async () => (await now()).law?.seconds ?? 0).toBeGreaterThan(2)
  await g.tap('write')
  const l = await g.spot('lever')
  await page.touchscreen.tap(l.x + l.w * 0.45, l.y + l.h * 0.5)
  await expect.poll(async () => (await now()).lever).toBe(0)
  const a = await now()
  // The cursor walks behind the 100 in `法则.光速 = 100` and makes it 10.
  for (let i = 0; i < 28; i++) await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Backspace')
  await expect.poll(async () => (await now()).hash).not.toBe(a.hash)
  await expect.poll(async () => (await now()).desk!.fault).toBeNull()
  expect(await now()).toMatchObject({ tick: a.tick, bodies: a.bodies })
  await g.tap('desk-undo')
  await expect.poll(async () => (await now()).hash).toBe(a.hash)
  expect((await now()).tick).toBe(a.tick)
  g.clean()
})

test('律文：用真的键盘写一个新机制，它立刻成为物理 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  const now = async () => (await g.peek()) as unknown as Ruled & { bodies: number; scene: string }
  await g.tap('table')
  await g.reaches('sandbox')
  await page.waitForTimeout(400)
  await g.tap('tab:3')
  await g.tap('blank')
  await expect.poll(async () => (await now()).desk?.lines ?? 0).toBe(4)
  // The writing desk slides in for 0.32 simulation seconds. Hit the sky
  // after that movement, with the final projection and touch regions.
  await g.settle(0.4)
  const { width, height } = page.viewportSize()!
  // What stands there already works: a touch gives birth to a stone.
  const before = (await now()).bodies
  await page.touchscreen.tap(width * 0.3, height * 0.25)
  await expect.poll(async () => (await now()).bodies).toBe(before + 1)
  // One more rule at the end of the page, letter by letter.
  await page.keyboard.type('\nlet done = false\nfn tick(s) {\nif not done {')
  await expect.poll(async () => (await now()).desk!.fault).not.toBeNull()
  // Half a sentence changes nothing: what ran before runs on.
  expect((await now()).law).toMatchObject({ broken: false })
  await page.keyboard.type('\ndone = truu')
  await page.keyboard.press('Backspace')
  await page.keyboard.type('e\nmake(ice, vec(5, 0, 6))\n}\n}')
  await expect.poll(async () => (await now()).desk!.fault).toBeNull()
  await expect.poll(async () => (await now()).bodies).toBe(before + 2)
  expect((await now()).law).toMatchObject({ broken: false })
  g.clean()
})
})

test('沙盒的控件都在屏幕里 @layout', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  const { width, height } = page.viewportSize()!
  const inside = async (names: string[]) => { for (const n of names) { const s = await g.spot(n); expect(s.x, n).toBeGreaterThanOrEqual(-14); expect(s.y, n).toBeGreaterThanOrEqual(-14); expect(s.x + s.w, n).toBeLessThanOrEqual(width + 14); expect(s.y + s.h, n).toBeLessThanOrEqual(height + 14); expect(Math.min(s.w, s.h), `${n} 太小`).toBeGreaterThanOrEqual(26) } }
  await inside(['tab:0', 'tab:2', 'shut', 'scene:0', 'scene:10'])
  await page.screenshot({ path: info.outputPath('scenes.png') })
  await g.tap('scene:1')
  await page.waitForTimeout(600)
  await inside(['back', 'menu', 'lever', 'time', 'tool:0', 'tool:5'])
  // Nothing lies under anything else.
  const [l, m, t] = [await g.spot('lever'), await g.spot('time'), await g.spot('tool:5')]
  expect(l.y + l.h).toBeLessThanOrEqual(t.y + 2)
  expect(t.y + t.h).toBeLessThanOrEqual(m.y + 12)
  await g.tap('tool:5')
  await page.waitForTimeout(300)
  await inside(['size'])
  await page.screenshot({ path: info.outputPath('table.png') })
  await g.tap('menu')
  await page.waitForTimeout(400)
  await inside(['g', 'pow', 'c', 'dim:0', 'hit:3', 'shape:1', 'lean', 'home'])
  await page.screenshot({ path: info.outputPath('laws.png') })
  g.clean()
})
