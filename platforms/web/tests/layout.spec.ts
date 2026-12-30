import { expect, test } from '@playwright/test'
import { Game } from './game'

// Measure the full set in a single submitted frame, including hit padding.
// A control can be inside the canvas and still be hidden behind a later one.
async function controls(g: Game, names: string[]) {
  const { width, height } = g.page.viewportSize()!
  const boxes = await g.page.evaluate((ids) => {
    const game = (window as Window & { infinity?: { game: { spot(s: string): Float32Array | undefined } } }).infinity!.game
    if ('DeviceMotionEvent' in window && navigator.maxTouchPoints && ids.includes('buz')) ids.push('gyr')
    return ids.map((id) => {
      const spot = game.spot(id)
      if (!spot) throw Error(`找不到 ${id}`)
      const [x, y, w, h] = spot
      return { id, x: x!, y: y!, w: w!, h: h! }
    })
  }, names)
  for (const [i, a] of boxes.entries()) {
    expect(Math.min(a.w, a.h), a.id).toBeGreaterThanOrEqual(32)
    expect(Math.min(a.x, a.y, width - a.x - a.w, height - a.y - a.h), a.id).toBeGreaterThanOrEqual(-0.01)
    for (const b of boxes.slice(0, i)) {
      const dx = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
      const dy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
      expect(Math.min(dx, dy), `${a.id} 与 ${b.id} 的触控重叠`).toBeLessThan(0.01)
    }
  }
}
const settings = ['back', 'rates', 'wipe', 'lab', 'tier:0', 'tier:1', 'tier:2', 'tier:3', 'tier:4', 'snd', 'mus', 'sen', 'buz', 'flp', 'clm']

const inside = async (g: Game, names: string[]) => {
  const { width, height } = g.page.viewportSize()!
  for (const n of names) {
    const s = await g.spot(n)
    expect(s.x, `${n} 的左边`).toBeGreaterThanOrEqual(-14)
    expect(s.y, `${n} 的上边`).toBeGreaterThanOrEqual(-14)
    expect(s.x + s.w, `${n} 的右边`).toBeLessThanOrEqual(width + 14)
    expect(s.y + s.h, `${n} 的下边`).toBeLessThanOrEqual(height + 14)
    expect(Math.min(s.w, s.h), `${n} 对手指来说太小`).toBeGreaterThanOrEqual(28)
  }
}
test('控件都在屏幕里，并且手指按得到 @layout', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await inside(g, ['rooms', 'set'])
  await page.screenshot({ path: info.outputPath('home.png') })
  await g.tap('set')
  await g.reaches('settings')
  await g.spot('wipe')
  await controls(g, settings)
  await page.screenshot({ path: info.outputPath('settings.png') })
  await g.tap('wipe')
  await g.spot('dismiss')
  await controls(g, ['confirm', 'dismiss'])
  await g.tap('dismiss')
  await expect.poll(async () => (await g.peek()).confirm).toBe(false)
  await g.tap('back')
  await g.reaches('home')
  await g.tap('rooms')
  await g.reaches('atlas')
  await inside(g, ['room:0', 'room:3', 'room:12', 'room:15', 'enter', 'maze', 'back'])
  await page.screenshot({ path: info.outputPath('atlas.png') })
  g.clean()
})
test('旋转屏幕时画面跟着改变', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  const a = await g.stats()
  expect(a.height).toBeGreaterThan(a.width)
  await page.setViewportSize({ width: 844, height: 390 })
  await expect.poll(async () => { const s = await g.stats(); return s.width > s.height }).toBe(true)
  await inside(g, ['rooms', 'set'])
  await g.tap('set')
  await g.reaches('settings')
  await g.spot('wipe')
  for (const [width, height] of [[568, 320], [390, 390], [320, 568]] as const) {
    await page.setViewportSize({ width, height })
    // Power or memory limits can lower scene resolution independently of the window.
    await expect.poll(async () => { const s = await g.stats(); return Math.abs(s.width / s.height - width / height) }).toBeLessThan(0.02)
    await g.spot('wipe')
    await controls(g, settings)
    await page.screenshot({ path: info.outputPath(`settings-${width}.png`) })
  }
  await g.tap('wipe')
  await g.spot('confirm')
  await page.keyboard.press('Escape')
  await expect.poll(async () => (await g.peek()).confirm).toBe(false)
  await g.reaches('settings')
  await g.tap('wipe')
  await g.tap('confirm')
  await expect.poll(async () => (await g.peek()).cleared).toBe(true)
  g.clean()
})
