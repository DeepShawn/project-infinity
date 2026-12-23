import { expect, test } from '@playwright/test'
import { Game } from './game'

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
  await inside(g, ['back', 'wipe'])
  await page.screenshot({ path: info.outputPath('settings.png') })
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
  g.clean()
})
