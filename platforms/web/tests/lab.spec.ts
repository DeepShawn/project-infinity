import { expect, test, type Page } from '@playwright/test'

type Lab = { lab?: { done: boolean; outcomes: ({ id: string; ok: boolean; same: boolean; hash: string } | undefined)[]; speeds: Record<string, number>; paces: Record<string, { fps: number; memory: number }> } }

async function open(page: Page, query = ''): Promise<string[]> {
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()) })
  page.on('request', (r) => { if (!/^(http:\/\/localhost|data:|blob:)/.test(r.url())) errors.push(`外部请求 ${r.url()}`) })
  await page.goto(`./lab.html${query}`)
  await page.waitForFunction(() => (window as Lab).lab?.done, undefined, { timeout: 90_000 })
  return errors
}

test('每个实验都成立，并且与原生逐位相同', async ({ page }, info) => {
  const errors = await open(page)
  const out = await page.evaluate(() => (window as Lab).lab!.outcomes)
  expect(out.length).toBeGreaterThanOrEqual(29)
  expect(out.find((o) => o?.id === 'courier')).toMatchObject({ ok: true, same: true })
  // The numbers in tests/golden.txt were written by the native engine.
  expect(out.filter((o) => !o?.ok || !o.same)).toEqual([])
  await expect(page.locator('#score')).toContainText('全部成立')
  await page.locator('#t-slice').scrollIntoViewIfNeeded()
  await page.waitForTimeout(1200)
  await page.screenshot({ path: info.outputPath('lab.png') })
  // A finger on a curve tells the numbers under it.
  const c = await page.locator('#t-slice canvas').boundingBox()
  await page.mouse.move(c!.x + c!.width * 0.52, c!.y + c!.height * 0.5)
  await expect(page.locator('#t-slice .tip')).toContainText('沿棱')
  expect(errors).toEqual([])
})

test('测速与放映：真正的游戏在实验室里运行', async ({ page }) => {
  test.slow()
  const errors = await open(page, '?quick=1&gpu=webgl')
  await page.click('#measure')
  await expect(page.locator('#measure')).toHaveText('再测一次')
  const speeds = await page.evaluate(() => (window as Lab).lab!.speeds)
  expect(Object.keys(speeds).length).toBeGreaterThan(6)
  expect(Object.values(speeds).every((v) => v > 0)).toBe(true)
  await page.evaluate(() => { document.querySelectorAll<HTMLInputElement>('#choose input').forEach((c, i) => { c.checked = i === 0 }) })
  await page.click('#roll')
  await expect(page.locator('#stage')).toBeVisible()
  await expect(page.locator('#stage')).toBeHidden({ timeout: 180_000 })
  const paces = await page.evaluate(() => (window as Lab).lab!.paces)
  expect(Object.keys(paces)).toEqual(['0 0', '1 0', '2 0', '3 0', '4 0'])
  expect(Object.values(paces).every((p) => p.fps > 0 && p.memory > 1e6)).toBe(true)
  await expect(page.locator('#words')).toContainText('行星的地面：省电')
  // The game that was measured has left nothing behind on this device.
  expect(await page.evaluate(async () => (await indexedDB.databases()).map((d) => d.name))).toEqual([])
  expect(errors).toEqual([])
})

test('实验室在各种屏幕上都放得下 @layout', async ({ page }, info) => {
  const errors = await open(page)
  const [wide, room] = await page.evaluate(() => [document.documentElement.scrollWidth, innerWidth])
  expect(wide).toBeLessThanOrEqual(room!)
  await page.screenshot({ path: info.outputPath('lab.png'), fullPage: true })
  expect(errors).toEqual([])
})
