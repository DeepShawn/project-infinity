import { expect, test } from '@playwright/test'
import { Game } from './game'

// A normal shared address. Ten metres from the stele in the first town of world 7.
const SQUARE = '4oieVwF7p-IGowFkAkFERFKEAQcAAAGAgAQBBOMBALMCAQEDAAGe9bPAfwOBP7Ib36xiSK8_vczNZGnw7z8AcT0K16NwzT_rscouCOnRv8gpRnpUV9c_I_IyzbqsvT-j94qB3CzsP5gHrabG5Fw_AAcBLz2HRNRFsOu_ZKKGdzwG4D9rLgjW8AOYvyGwcmiR7bw_Rk9MSxOByfDzoKObpsABBTQEIbZAAA'
type Street = { i: number; here: boolean; homes: number; ruins: number; walkers: number; x: number; z: number; age: number; subject: string | null }
type Tale = { year: number; signs: number; waits: boolean; other: boolean; open: boolean; running: boolean; local: Street | null }
async function tale(g: Game): Promise<Tale | null> {
  const data = (await g.peek()).folk as unknown as Tale | null
  // annals reports metres to two decimal places. A return to the same
  // centimetre can read -0.00 or 0.00. Keep every nonzero value exact.
  if (data?.local) {
    if (Object.is(data.local.x, -0)) data.local.x = 0
    if (Object.is(data.local.z, -0)) data.local.z = 0
  }
  return data
}
const start = async (g: Game) => {
  await g.open('', `#w=${SQUARE}`)
  await g.reaches('explore')
  await expect.poll(async () => (await tale(g))?.local?.here, { timeout: 120_000 }).toBe(true)
  await expect.poll(async () => (await g.peek()).solid, { timeout: 120_000 }).toBe(true)
}

test.describe('城镇', () => {
  test.use({ viewport: { width: 300, height: 600 } })
  test('把三段城史拓成四维谜题，试玩后回到同一地点 @gpu', async ({ page }, info) => {
    test.slow()
    const g = new Game(page, info)
    await start(g)
    // The terrain can be solid before the first settled view of the town.
    // Keep this frame so a failed hit can be checked against the actual stele.
    await g.settle(0.5)
    await expect.poll(async () => {
      const v = await g.peek()
      return [v.solid, v.feet, v.landing, (await g.stats()).transitioning]
    }).toEqual([true, true, false, false])
    const t = (await tale(g))!
    await page.screenshot({ path: info.outputPath('before-imprint.png') })
    await page.touchscreen.tap(119, 236)
    await expect.poll(async () => (await tale(g))?.local?.subject).toBe('building')
    await g.tap('imprint')
    await g.reaches('studio')
    const p = (await g.peek()) as unknown as { paper: number[]; name: string }
    expect(p).toMatchObject({ page: 1, four: true, slot: 0, valid: true, solved: false })
    expect(p.name).toMatch(/城印$/)
    const page0 = p.paper.slice(0, 49)
    const page1 = p.paper.slice(49, 98)
    const page2 = p.paper.slice(98)
    expect(page1.slice(21, 28)).toEqual(new Array(7).fill(1))
    expect(page0.filter((c) => c === 1).length).toBeLessThan(page1.filter((c) => c === 1).length)
    expect(page2[10]).toBe(3)
    await page.screenshot({ path: info.outputPath('imprint.png') })
    await g.tap('test')
    await g.reaches('chamber')
    expect((await g.peek()).level).toBe(p.name)
    await g.tap('pause')
    await g.tap('m4')
    await g.reaches('studio')
    await g.tap('back')
    await g.tap('leave')
    await g.reaches('explore')
    await expect.poll(() => tale(g)).toMatchObject({ year: t.year, local: { x: t.local!.x, z: t.local!.z, homes: t.local!.homes } })
    g.clean()
  })
  test('街上点选实物，走回定居之初，再向前推进和暂停 @gpu', async ({ page }, info) => {
    test.slow()
    const g = new Game(page, info)
    await start(g)
    const t = (await tale(g))!
    expect(t.year).toBe(5665)
    expect(t.local).toMatchObject({ i: 0, homes: 23, ruins: 0, age: 5 })
    expect(t.local!.walkers).toBeGreaterThan(0)
    await page.screenshot({ path: info.outputPath('market.png') })
    // Touch the top half of the stele, above the heads of the walkers.
    await page.touchscreen.tap(119, 236)
    await expect.poll(async () => (await tale(g))?.local?.subject).toBe('building')
    await page.screenshot({ path: info.outputPath('stele.png') })
    await g.tap('street-year')
    await expect.poll(async () => (await tale(g))?.year).toBe(110)
    await expect.poll(async () => (await tale(g))?.local?.homes).toBeLessThan(t.local!.homes)
    await g.tap('city-next')
    const b = (await tale(g))!
    expect(b.year).toBeGreaterThan(110)
    await g.tap('city-prev')
    await expect.poll(async () => (await tale(g))?.year).toBe(110)
    await page.screenshot({ path: info.outputPath('first.png') })
    const line = await g.spot('years')
    await page.touchscreen.tap(line.x + 1, line.y + line.h / 2)
    await expect.poll(async () => (await tale(g))?.local?.homes).toBe(0)
    expect((await tale(g))!.local!.walkers).toBe(0)
    await g.tap('city-next')
    await expect.poll(async () => (await tale(g))?.year).toBe(110)
    await g.tap('run')
    await expect.poll(async () => (await tale(g))?.year).toBeGreaterThan(110)
    await g.tap('back')
    await expect.poll(async () => (await tale(g))?.running).toBe(false)
    const stopped = (await tale(g))!.year
    await g.spot('city-record')
    expect((await tale(g))!.year).toBe(stopped)
    g.clean()
  })

  test('两生街：同一年、同一个街口，两条历史有不同的废墟 @gpu', async ({ page, browserName }, info) => {
    test.slow()
    test.skip(browserName !== 'chromium', '长按使用 Chromium 的触屏调试协议')
    const g = new Game(page, info)
    await start(g)
    const original = (await tale(g))!.local!
    await g.tap('city-record')
    await g.tap('city-seal')
    const s = await g.spot('seal:4')
    const centre: [number, number] = [s.x + s.w / 2, s.y + s.h / 2]
    await g.drag(centre, centre, 2200)
    await expect.poll(async () => (await tale(g))?.signs).toBe(1)
    await expect.poll(async () => (await tale(g))?.other, { timeout: 120_000 }).toBe(true)
    await g.tap('visit-place')
    await expect.poll(async () => (await tale(g))?.local?.ruins).toBeGreaterThan(original.ruins)
    const after = (await tale(g))!.local!
    expect(after.homes).toBeLessThan(original.homes)
    await page.screenshot({ path: info.outputPath('ruins.png') })
    await g.tap('history-switch')
    await expect.poll(async () => (await tale(g))?.local?.homes).toBe(original.homes)
    const back = (await tale(g))!
    expect(back.signs).toBe(0)
    expect(back.year).toBe(5665)
    expect(back.local).toMatchObject({ ruins: original.ruins, x: original.x, z: original.z })
    await page.screenshot({ path: info.outputPath('before.png') })
    await g.tap('history-switch')
    const damaged = { year: 5665, signs: 1, waits: false, other: true, local: { i: 0, here: true, homes: after.homes, ruins: after.ruins, x: original.x, z: original.z } }
    await expect.poll(() => tale(g)).toMatchObject(damaged)
    await g.tap('annals-shut')
    await g.tap('back')
    await g.reaches('home')
    await page.goto('about:blank')
    await g.open()
    await g.tap('explore')
    // A newly opened map and its two background histories can arrive in different frames.
    await expect.poll(() => tale(g), { timeout: 120_000 }).toMatchObject(damaged)
    await g.tap('city-record')
    await g.tap('history-switch')
    await expect.poll(async () => (await tale(g))?.local?.ruins).toBe(original.ruins)
    g.clean()
  })
})
