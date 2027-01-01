import { readFile } from 'node:fs/promises'
import { expect, test, type Page } from '@playwright/test'
import type { Pace } from '../src/film'

type Lab = { lab?: { done: boolean; outcomes: ({ id: string; ok: boolean; same: boolean; hash: string } | undefined)[]; speeds: Record<string, number>; paces: Record<string, Pace> } }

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
  expect(out.length).toBeGreaterThanOrEqual(75)
  expect(out.find(t=>t?.id==='duet')).toMatchObject({ok:true,same:true,hash:'e19ba3ec33f5fc3b'})
  expect(out.find(t=>t?.id==='inkshadow')).toMatchObject({ok:true,same:true,hash:'95d4276e93466312'})
  expect(out.find(t => t?.id === 'parallax')).toMatchObject({ok:true,same:true,hash:'4b424907009e4ffe'})
  expect(out.find(t => t?.id === 'lesson')).toMatchObject({ok:true,same:true,hash:'9c040f42dc8fd07a'})
  expect(out.find(t => t?.id === 'righting')).toMatchObject({ok:true,same:true,hash:'674d92a107f3cccc'})
  expect(out.find(t => t?.id === 'twins')).toMatchObject({ok:true,same:true,hash:'73ae93d19d053785'})
  expect(out.find(t => t?.id === 'returning')).toMatchObject({ok:true,same:true,hash:'3cff55c93bede970'})
  expect(out.find(t => t?.id === 'narrows')).toMatchObject({ok:true,same:true,hash:'24000becec071245'})
  expect(out.find(t => t?.id === 'detour')).toMatchObject({ok:true,same:true,hash:'7035580c9c31ccca'})
  expect(out.find(t => t?.id === 'spin')).toMatchObject({ok:true,same:true,hash:'ab8c692bc4215a12'})
  expect(out.find(t => t?.id === 'armillary')).toMatchObject({ok:true,same:true,hash:'52f9a8593ab936d3'})
  expect(out.find(t => t?.id === 'dark-star')).toMatchObject({ok:true,same:true,hash:'c9fb339f920435bd'})
  expect(out.find(o=>o?.id==='rain')).toMatchObject({ok:true,same:true,hash:'789d4beb7d43ec34'})
  expect(out.find((o) => o?.id === 'sling')).toMatchObject({ok:true,same:true,hash:'65f3b31dcb73ff8d'})
  expect(out.find((o) => o?.id === 'photon')).toMatchObject({ok:true,same:true,hash:'9c286bdb6ab662e7'})
  expect(out.find((o) => o?.id === 'bezel')).toMatchObject({ok:true,same:true,hash:'f13b36f2f189ccd1'})
  expect(out.find((o) => o?.id === 'aural')).toMatchObject({ok:true,same:true,hash:'a43a1fc9c2bc7451'})
  expect(out.find((o) => o?.id === 'sonar')).toMatchObject({ok:true,same:true,hash:'0ade34b2a8cb16cf'})
  expect(out.find((o) => o?.id === 'undertow')).toMatchObject({ok:true,same:true,hash:'0f9c200b449aa2ff'})
  expect(out.find((o) => o?.id === 'meridian')).toMatchObject({ok:true,same:true,hash:'d756dfa2fd4229b8'})
  expect(out.find((o) => o?.id === 'reef')).toMatchObject({ok:true,same:true,hash:'03223a6a8702e737'})
  expect(out.find((o) => o?.id === 'ripple')).toMatchObject({ok:true,same:true,hash:'49acfd16b2471eb1'})
  expect(out.find((o) => o?.id === 'braid')).toMatchObject({ok:true,same:true,hash:'8bf193f2ad8b3e2a'})
  expect(out.find((o) => o?.id === 'axiom')).toMatchObject({ok:true,same:true,hash:'145b92a6c9a404f9'})
  expect(out.find((o) => o?.id === 'chime')).toMatchObject({ok:true,same:true,hash:'d5921754ca6c2eda'})
  expect(out.find((o) => o?.id === 'courier')).toMatchObject({ ok: true, same: true })
  expect(out.find((o) => o?.id === 'prism')).toMatchObject({ok:true,same:true,hash:'0312e8c8fe24128a'})
  expect(out.find((o) => o?.id === 'horizon')).toMatchObject({ok:true,same:true,hash:'7a85d2829e31f4a7'})
  expect(out.find((o) => o?.id === 'facets')).toMatchObject({ok:true,same:true,hash:'6c58e4ad5bd668f9'})
  expect(out.find((o) => o?.id === 'kin')).toMatchObject({ok:true,same:true,hash:'b89e411a014838f7'})
  expect(out.find((o) => o?.id === 'umbra')).toMatchObject({ ok: true, same: true, hash: '51b9e37e5d31f758' })
  expect(out.find((o) => o?.id === 'tide')).toMatchObject({ ok: true, same: true, hash: '7d1ab1466ff3320f' })
  expect(out.find((o) => o?.id === 'ruler')).toMatchObject({ ok: true, same: true, hash: 'eebf494c5a7272d9' })
  expect(out.find((o) => o?.id === 'postlight')).toMatchObject({ ok: true, same: true, hash: '0e37c15665f251c1' })
  expect(out.find((o) => o?.id === 'ferry')).toMatchObject({ ok: true, same: true, hash: 'efe3ac2a9d3373f2' })
  expect(out.find((o) => o?.id === 'relay')).toMatchObject({ ok: true, same: true, hash: 'bf7773a93ccee796' })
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
  const rain=page.locator('#t-rain')
  await expect(rain.locator('dd')).toHaveCount(5)
  await expect(rain.locator('dd').first()).toContainText('双中 9 / 81')
  await rain.scrollIntoViewIfNeeded()
  const r=await rain.locator('canvas').boundingBox()
  await page.mouse.move(r!.x+r!.width*0.75,r!.y+r!.height*0.5)
  await expect(rain.locator('.tip')).toContainText('双中')
  await rain.screenshot({path:info.outputPath('rain-lab.png')})
  await rain.locator('summary').click()
  const series=rain.locator('tr')
  await expect(series).toHaveCount(1+181*3)
  for(const [i,key,value] of [[1,'甲','45'],[2,'乙','45'],[3,'双中','9']] as const) {
    const tail=series.nth(i*181).locator('td')
    await expect(tail.first()).toHaveText(key)
    await expect(tail.last()).toHaveText(value)
  }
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
  const ground = paces['3 0']!
  expect(ground.terrainDrawn).toBeGreaterThan(0)
  expect(ground.pieces).toBeGreaterThan(0)
  await expect(page.locator('#pace')).toContainText(`分区 ${ground.pieces}/${ground.pieceLimit}`)
  await expect(page.locator('#words')).toContainText(`分区保留 ${ground.pieces}/${ground.pieceLimit}，提交 ${ground.terrainIndices} 个地形索引`)
  console.log('Ground meter',JSON.stringify(ground))
  const street = paces['4 0']!
  expect(street.terrainDrawn).toBeGreaterThan(0)
  expect(street.terrainDrawn).toBeLessThan(street.terrain)
  expect(street.pieces).toBeGreaterThan(0)
  await expect(page.locator('#pace')).toContainText(`分区 ${street.pieces}/${street.pieceLimit}`)
  await expect(page.locator('#words')).toContainText(`提交 ${street.terrainIndices} 个地形索引`)
  expect(paces['1 0']!.terrain).toBe(0)
  await expect(page.locator('#pace')).toContainText(`地块 ${street.terrainDrawn}/${street.terrain}`)
  await expect(page.locator('#words')).toContainText(`从 ${street.terrain} 块候选地形中提交 ${street.terrainDrawn} 块`)
  expect(Object.keys(paces)).toEqual(['0 0', '1 0', '2 0', '3 0', '4 0', '5 0'])
  const hole = paces['5 0']!
  expect(hole.lensWidth).toBeGreaterThanOrEqual(hole.width)
  expect(hole.lensHeight).toBeGreaterThanOrEqual(hole.height)
  expect([4, 8]).toContain(hole.lensBytes / (hole.lensWidth * hole.lensHeight))
  expect(hole.lensIdle).toBe(0)
  expect(street).toMatchObject({lensWidth:0,lensHeight:0,lensBytes:0,lensIdle:0})
  const footprint = (hole.lensBytes / 1048576).toFixed(2) + ' MiB'
  await expect(page.locator('#pace')).toContainText('透镜 ' + footprint)
  await expect(page.locator('#words')).toContainText('末帧透镜副本 ' + footprint + '（' + hole.lensWidth + ' × ' + hole.lensHeight + '），使用中')
  for (const p of Object.values(paces)) {
    expect(p.frames).toBeGreaterThanOrEqual(2)
    expect(p.fps).toBeCloseTo(1000 * p.frames / p.elapsed, 6)
    expect(p.memory).toBeGreaterThan(1e6)
    expect(p.slow).toBeGreaterThanOrEqual(p.median)
    expect(p.slow).toBeLessThanOrEqual(p.max)
    expect(p.stall).toBe(Math.max(p.max, p.lead, p.tail))
    expect(p.terrainDrawn).toBeGreaterThanOrEqual(0)
    expect(p.terrainDrawn).toBeLessThanOrEqual(p.terrain)
    expect(p.pieceLimit%4).toBe(0)
    expect(p.pieceLimit).toBeLessThanOrEqual(p.terrain*4)
    expect(p.pieces).toBeLessThanOrEqual(p.pieceLimit)
    expect(p.pieces).toBeLessThanOrEqual(p.terrainDrawn*4)
    expect(p.pieces).toBeGreaterThanOrEqual(p.terrainDrawn)
    expect(p.terrainIndices).toBe(p.pieces*1728)
    expect(p.lead + p.tail + p.max).toBeLessThanOrEqual(p.elapsed + 0.1)
    expect(p.width * p.height).toBeGreaterThan(0)
  }
  const data = page.waitForEvent('download')
  await page.click('#export')
  const report = JSON.parse(await readFile(await (await data).path(), 'utf8'))
  expect(report.schema).toBe('infinity-lab/1')
  expect(report.quick).toBe(true)
  expect(report.sessions.roll.state).toBe('complete')
  expect(report.sessions.roll.elapsed).toBeGreaterThan(0)
  expect(report.paces).toEqual(paces)
  expect(report.trials.length).toBeGreaterThanOrEqual(51)
  await expect(page.locator('#words')).toContainText('行星的地面：省电')
  // Cancelling while the next engine is still loading leaves no active frame.
  await page.click('[data-minutes="30"]')
  await page.click('#stop')
  await expect(page.locator('#stage')).toBeHidden()
  await expect(page.locator('#words')).toContainText('已手动停止')
  await expect(page.locator('#screen iframe')).toHaveCount(0)
  // The game that was measured has left nothing behind on this device.
  expect(await page.evaluate(async () => (await indexedDB.databases()).map((d) => d.name))).toEqual([])
  expect(errors).toEqual([])
})

test('实验室在各种屏幕上都放得下 @layout', async ({ page }, info) => {
  const errors = await open(page)
  // A narrow screen can produce a document taller than WebKit's 32,767 px
  // bitmap limit. Clip in document coordinates, without resizing the viewport
  // or scrolling a sticky navigation bar across the content.
  const size = () => page.evaluate(async () => {
    await document.fonts.ready
    const root = document.documentElement
    return { width: root.scrollWidth, height: root.scrollHeight, room: innerWidth }
  })
  const { width, height, room } = await size()
  expect(width).toBeLessThanOrEqual(room)
  expect(width).toBeGreaterThan(0)
  expect(height).toBeGreaterThan(0)
  // Balance slices so a one-pixel remainder cannot become a standalone image.
  const stride = Math.ceil(height / Math.ceil(height / 4096))
  const tiles = []
  let top = 0
  while (top < height) {
    const name = top === 0 ? 'lab.png' : 'lab-' + top + '.png'
    const clip = { x: 0, y: top, width, height: Math.min(stride, height - top) }
    const png = await page.screenshot({ path: info.outputPath(name), fullPage: true, scale: 'css', clip })
    const pixels = [png.readUInt32BE(16), png.readUInt32BE(20)]
    expect(pixels, name).toEqual([width, clip.height])
    tiles.push({ name, ...clip })
    top += clip.height
  }
  expect(top).toBe(height)
  expect(await size()).toEqual({ width, height, room })
  await info.attach('lab-tiles.json', {
    body: JSON.stringify({ width, height, room, tiles }), contentType: 'application/json',
  })
  expect(errors).toEqual([])
})
