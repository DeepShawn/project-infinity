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
  expect(await g.screen()).toBe('home')
})
