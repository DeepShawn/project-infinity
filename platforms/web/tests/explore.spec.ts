import { readFile } from 'node:fs/promises'
import { expect, test } from '@playwright/test'
import { Game } from './game'

test.describe('整段飞行', () => {
// A long flight, drawn by a processor and not by a graphics card: the smaller the picture, the sooner it is over.
test.use({ viewport: { width: 270, height: 480 } })
test('探索：一触之后，从宇宙网落到一颗行星的地面', async ({ page }, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const start = await g.peek()
  expect(Number(start.lg)).toBeGreaterThan(24)
  await g.tap('core')
  // One flight through all scales, without a loading screen: the height only ever falls.
  let last = Number(start.lg)
  await expect.poll(async () => {
    const p = await g.peek(), lg = Number(p.lg)
    expect(lg).toBeLessThan(last + 0.8)
    last = lg
    return p.feet === true && p.flying === false && lg < 0.6
  }, { timeout: 200_000, intervals: [250] }).toBe(true)
  await page.waitForTimeout(1500)
  const [dark, middle, bright] = await g.shades()
  expect(dark).toBeLessThan(0.7)
  expect(middle + bright).toBeGreaterThan(0.3)
  await page.screenshot({ path: info.outputPath('ground.png') })
  // The law stands within reach, and opens its first room.
  await g.tap('core')
  await g.reaches('chamber')
  // A law room shares its solver with the star atlas. Pause has to freeze
  // both the traveller and the guide, even while the worker finishes.
  await g.tap('pause')
  await g.tap('m2')
  await expect.poll(async () => Number((await g.peek()).guideTick)).toBeGreaterThan(0)
  await g.tap('pause')
  const paused = await g.peek()
  const frame = await g.frames()
  await expect.poll(() => g.frames()).toBeGreaterThan(frame + 3)
  expect((await g.peek()).guideTick).toBe(paused.guideTick)
  await g.tap('m2')
  await expect.poll(async () => (await g.peek()).guide).toBe(false)
  g.clean()
})
})

test('探索的第一幅画面 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const n = await g.frames()
  await expect.poll(() => g.frames()).toBeGreaterThan(n + 12)
  const [dark, middle, bright] = await g.shades()
  expect(dark).toBeGreaterThan(0.2)
  expect(middle + bright).toBeGreaterThan(0.01)
  g.clean()
})

test('探索：双指撑开就缩小自己，刻度尺也行', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '多点触控由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const { width, height } = page.viewportSize()!
  const a = Number((await g.peek()).lg)
  await g.spread([width * 0.45, height * 0.45], 30, 130, 300)
  const b = Number((await g.peek()).lg)
  expect(b).toBeLessThan(a - 0.2)
  const r = await g.spot('ruler')
  await g.drag([r.x + r.w / 2, r.y + r.h / 2], [r.x + r.w / 2, r.y + r.h * 0.8], 1500)
  expect(Number((await g.peek()).lg)).toBeLessThan(b - 0.3)
  g.clean()
})

test('拍照得到一张真正的 PNG', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '下载事件只在 Chromium 中检查')
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const eye = await g.spot('photo')
  const file = page.waitForEvent('download')
  await g.tap('photo')
  const f = await file
  expect(f.suggestedFilename()).toMatch(/^掌中无限-.+\.png$/)
  await f.saveAs(info.outputPath('photo.png'))
  // The world and a caption, without the buttons and without the flash of the shutter.
  const png = (await readFile(info.outputPath('photo.png'))).toString('base64')
  const seen = await page.evaluate(async ([b, x, y, w, h]) => {
    const i = await createImageBitmap(new Blob([Uint8Array.from(atob(b as string), (c) => c.charCodeAt(0))]))
    const c = new OffscreenCanvas(i.width, i.height).getContext('2d')!
    c.drawImage(i, 0, 0)
    const k = i.width / innerWidth
    const light = (x: number, y: number, w: number, h: number) => { const d = c.getImageData(x * k, y * k, w * k, h * k).data; let n = 0; for (let j = 0; j < d.length; j += 4) n = Math.max(n, d[j]! + d[j + 1]! + d[j + 2]!); return n }
    return { button: light(x as number, y as number, w as number, h as number), caption: light(0, innerHeight - 60, innerWidth, 60), width: i.width }
  }, [png, eye.x, eye.y, eye.w, eye.h] as const)
  expect(seen.button).toBeLessThan(120)
  expect(seen.caption).toBeGreaterThan(400)
  expect(seen.width).toBe((await g.stats()).width)
  g.clean()
})

test('图形设备被收走后自动恢复，反复丢失则改用 WebGL 2 @gpu', async ({ page }, info) => {
  test.skip(!info.project.name.includes('webgpu'), '只与 WebGPU 有关')
  await page.addInitScript(() => {
    const a = (globalThis as unknown as { GPUAdapter: { prototype: { requestDevice(...x: unknown[]): Promise<object> } } }).GPUAdapter.prototype
    const real = a.requestDevice
    // What a browser says when the driver has crashed, or when a phone needed the memory for something else.
    a.requestDevice = async function (...x) {
      const d = await real.apply(this, x)
      const lost = new Promise((r) => setTimeout(() => r({ reason: 'unknown', message: '测试：设备被收走' }), 1200))
      Object.defineProperty(d, 'lost', { value: lost })
      return d
    }
  })
  const g = await new Game(page, info).open()
  await expect.poll(async () => (await g.stats().catch(() => null))?.backend, { timeout: 60_000 }).toBe('Gl')
  await expect.poll(() => g.frames().catch(() => 0)).toBeGreaterThan(10)
  expect(await page.evaluate(() => Number(sessionStorage.getItem('losses')))).toBe(2)
  expect(await g.screen()).toBe('home')
})

/** A meadow of another universe, in the morning, with a herd in front. */
const MEADOW = '4oieVwHcHPEtiQExAUFERFKCAQYAAAGAgAgBBlkBagEBAgAB94Iz8TUR6T-TdRxwokuWPwlk7y3b4OM_AAYBAdAICQAXAQnwP5N44XqnEUUJKAhYMS4UEOLjvwgQECscZ3m7Euk_AAAAQOF6lD8'
type Beast = { name: string; age: number; mass: number }
type Me = { mood: string; speed: number; dead: boolean; at: [number, number]; time: number }

test.describe('动物', () => {
test.use({ viewport: { width: 300, height: 600 } })
test('动物：点一只，把整群拖回最早的祖先，再成为它、奔跑、倒流 @gpu @expedition', async ({ page, browserName }, info) => {
  test.slow()
  test.skip(browserName !== 'chromium', '按住与拖动由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open('', `#w=${MEADOW}`)
  await g.reaches('explore')
  const see = async () => (await g.peek()) as unknown as { beasts: [number, number]; beast: [number, number] | null; pet: Beast | null; me: Me | null }
  // Plants, evolution, bones: all of it is worked out here, before the first animal can be drawn.
  await expect.poll(async () => { const p = await see(); return p.beasts[1] > 0 && p.beast !== null }, { timeout: 120_000 }).toBe(true)
  const { width, height } = page.viewportSize()!
  await expect.poll(async () => {
    const at = (await see()).beast
    if (at) await (info.project.name === 'desktop' ? page.mouse.click(at[0] * width, at[1] * height) : page.touchscreen.tap(at[0] * width, at[1] * height))
    await page.waitForTimeout(400)
    return (await see()).pet !== null
  }, { timeout: 60_000 }).toBe(true)
  await page.screenshot({ path: info.outputPath('card.png') })
  // Back to the first ancestor: another body, another weight.
  const now = (await see()).pet!
  expect(now.age).toBe(1)
  const l = await g.spot('line')
  await g.drag([l.x + l.w - 8, l.y + l.h / 2], [l.x + 4, l.y + l.h / 2], 600)
  const then = (await see()).pet!
  expect(then.age).toBeLessThan(0.05)
  expect(Math.abs(Math.log(then.mass / now.mass))).toBeGreaterThan(0.05)
  await page.screenshot({ path: info.outputPath('ancestor.png') })
  // In its body: it runs where the thumb pushes.
  await g.tap('become')
  await expect.poll(async () => (await see()).me !== null).toBe(true)
  const from = (await see()).me!
  await g.drag([width * 0.22, height * 0.76], [width * 0.22, height * 0.64], 5000)
  const to = (await see()).me!
  expect(Math.hypot(to.at[0] - from.at[0], to.at[1] - from.at[1])).toBeGreaterThan(3)
  await page.screenshot({ path: info.outputPath('ride.png') })
  // And time can be taken back.
  const u = await g.spot('undo')
  await g.drag([u.x + u.w / 2, u.y + u.h / 2], [u.x + u.w / 2 + 1, u.y + u.h / 2], 1500)
  expect((await see()).me!.time).toBeLessThan(to.time)
  await g.tap('back')
  await expect.poll(async () => (await see()).me === null).toBe(true)
  await g.reaches('explore')
  g.clean()
})
})

/** The first living world of another universe, seen from above, in the morning. */
const GLOBE = '4oieVwE4ZsYWiwEzAUFERFKEAQcAAAGAgAQBBOMBALMCAQEDAAGODQtZ2O6AP-Tc86egRK8_38hywm3w7z8ABgECHUAHCQAXAQnwP5gHrabG5FwIMQARIAAQEgA'
type Folk = { year: number; people: number; signs: number; waits: boolean; shown: boolean; open: boolean; pick: number | null; town: [number, number] | null }

test.describe('文明', () => {
test.use({ viewport: { width: 300, height: 600 } })
test('编年：拖动一万两千年，给一座城一个征兆，历史从那里重活；离开再来，它还在 @gpu', async ({ page, browserName }, info) => {
  test.slow()
  test.skip(browserName !== 'chromium', '按住与拖动由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open('', `#w=${GLOBE}`)
  await g.reaches('explore')
  const folk = async () => (await g.peek()).folk as unknown as Folk | null
  // A worker lets them live through twelve thousand years, and draws the map of their lands.
  await expect.poll(async () => (await folk())?.shown, { timeout: 120_000 }).toBe(true)
  await g.tap('annals-on')
  await expect.poll(async () => (await folk())!.open).toBe(true)
  const c = await g.spot('years')
  const at = (k: number): [number, number] => [c.x + c.w * k, c.y + c.h * 0.5]
  await g.drag(at(0.95), at(0.6), 200)
  const late = (await folk())!
  expect(late.year).toBeGreaterThan(5500)
  await page.screenshot({ path: info.outputPath('late.png') })
  await g.drag(at(0.6), at(0.4), 200)
  const early = (await folk())!
  expect(early.year).toBeLessThan(late.year - 1000)
  expect(early.people).toBeLessThan(late.people)
  // A town on the turning globe.
  const { width, height } = page.viewportSize()!
  await expect.poll(async () => {
    const t = (await folk())!.town
    if (t) await page.touchscreen.tap(t[0] * width, t[1] * height)
    await page.waitForTimeout(400)
    return (await folk())!.pick
  }, { timeout: 60_000 }).not.toBe(null)
  // The seal has to be held until it falls. A tap sends both of its events at once: on a slow
  // machine every answer to a slower finger takes a whole picture, and it would really hold.
  const seal = await g.spot('seal:2')
  const mid: [number, number] = [seal.x + seal.w / 2, seal.y + seal.h / 2]
  await g.tap('seal:2')
  expect((await folk())!.signs).toBe(0)
  await expect.poll(async () => { if ((await folk())!.signs === 0) await g.drag(mid, mid, 4000); return (await folk())!.signs }, { timeout: 60_000 }).toBe(1)
  await expect.poll(async () => (await folk())!.waits, { timeout: 60_000 }).toBe(false)
  await page.screenshot({ path: info.outputPath('sign.png') })
  // Another visit finds the world as one has left it, until one takes the sign back.
  await g.tap('annals-shut')
  await g.tap('back')
  await g.reaches('home')
  await page.goto('about:blank')
  await g.open('', `#w=${GLOBE}`)
  await expect.poll(async () => { const f = await folk(); return f?.shown && !f.waits ? f.signs : -1 }, { timeout: 120_000 }).toBe(1)
  await g.tap('annals-on')
  await g.tap('sign-mark:0')
  await g.tap('recall')
  await expect.poll(async () => { const f = (await folk())!; return f.waits ? -1 : f.signs }, { timeout: 60_000 }).toBe(0)
  g.clean()
})
})
