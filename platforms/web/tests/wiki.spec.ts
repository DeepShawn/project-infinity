import {expect, test} from '@playwright/test'
import {Game} from './game'
import {readFileSync} from 'node:fs'

// The game owns the names and positions. A stale index can strand a player
// just as easily as a dead link.
const source = readFileSync(new URL('../../../game/src/app/armillary/places.rs', import.meta.url), 'utf8')
const labels = Array.from(source.matchAll(/^\s*\("([^"]+)",\s*"/gm), m => m[1])

test('玩家 Wiki · 按星盘找路，保留谜底，查词后能继续读 @layout', async ({page, browserName}, info) => {
  const errors:string[] = []
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', m => { if (m.type() === 'error') errors.push(m.text()) })
  await page.goto('./wiki.html')
  await expect(page.locator('#q')).toBeVisible()
  await expect(page.locator('h1')).toHaveText('从第一颗星出发')
  const count = await page.locator('article').count()
  expect(count).toBeGreaterThanOrEqual(40)
  expect(labels).toHaveLength(24)
  await expect(page.locator('.stations a')).toHaveText(labels.map((name, i) => String(i + 1).padStart(2,'0') + name))
  const full = await page.evaluate(() => {
    const anchors = Array.from(document.querySelectorAll<HTMLAnchorElement>('a[href^="#"]'))
    return {
      dead: anchors.filter(a => !document.getElementById(a.hash.slice(1))).map(a => a.href),
      unique: new Set(Array.from(document.querySelectorAll('[id]'),e=>e.id)).size === document.querySelectorAll('[id]').length,
      tooWide: document.documentElement.scrollWidth > window.innerWidth,
      tooSmall: Array.from(document.querySelectorAll('summary, nav a, .stations a')).some(el=>el.getBoundingClientRect().height<43)
    }
  })
  expect(full).toEqual({dead:[],unique:true,tooWide:false,tooSmall:false})
  // Playwright's WebKit capture injects a temporary inline style. Preserve
  // the no-inline CSP and fail on any real browser security warning.
  if (browserName === 'chromium') await page.screenshot({path:info.outputPath('wiki.png')})
  const q = page.locator('#q')
  await q.fill('换手机')
  await expect(page.locator('article:visible')).toHaveCount(1)
  await page.locator('#carry a[href="#stamp"]').click()
  await expect(page).toHaveURL(/#stamp$/)
  await expect(q).toHaveValue('')
  await expect(page.locator('#stamp')).toBeInViewport()
  await q.fill('２４')
  await expect(page.locator('#carry')).toBeVisible()
  await q.fill('同船 快门')
  await expect(page.locator('article:visible')).toHaveCount(1)
  await expect(page.locator('#camera')).toBeVisible()
  await expect(page.locator('#camera .answer li:visible')).toHaveCount(0)
  await expect(page.locator('#camera .answer li')).toHaveCount(5)
  await q.fill('2.1837')
  await expect(page.locator('#matches')).toContainText('没有找到')
  await q.fill('直门 收录')
  await expect(page.locator('article:visible')).toHaveCount(1)
  await expect(page.locator('#rift')).toBeVisible()
  await expect(page.locator('.answer p:visible')).toHaveCount(0)
  await q.fill('2.375')
  await expect(page.locator('#matches')).toContainText('没有找到')
  await page.locator('#clear').click()
  await page.locator('.first').click()
  await expect(page.locator('#triangle')).toBeInViewport()
  await page.locator('#triangle .answer summary').click()
  await expect(page.locator('#triangle .answer p')).toBeVisible()
  await expect(page.locator('#triangle .answer strong')).toHaveText('02 → 12 → 01')
  await expect(page.locator('#rift .answer p:visible')).toHaveCount(0)
  await page.locator('.stations a[href="#eclipse"]').click()
  await expect(page.locator('#eclipse')).toBeInViewport()
  await expect(page.locator('article:visible')).toHaveCount(count)
  expect(errors).toEqual([])
})

// Exercise the actual link in both directions. The guide by itself
// never boots the engine or asks for a network connection.
test('玩家 Wiki · 首页离线查阅，再进游戏 @layout @gpu', async ({page, context, browserName}, info) => {
  test.slow()
  const g = await new Game(page, info).open('&sw=1')
  await g.reaches('home')
  await g.fits(['set','inbox','letter','armillary','harbor','wiki','braid'])
  await expect.poll(() => page.evaluate(() =>
    (window as Window & {infinity?: {page:{edition():{phase:string}}}}).infinity?.page.edition().phase
  ), {timeout:75_000}).toBe('ready')
  await g.settle()
  await g.capture('wiki-entry')
  if (browserName === 'chromium') await context.setOffline(true)
  await g.tap('wiki')
  const reader = page.frameLocator('dialog.handbook iframe')
  const close = page.getByRole('button',{name:'返回游戏'})
  await expect(reader.locator('#q')).toBeVisible()
  const paused = await g.stats()
  await reader.locator('#q').fill('星印')
  await expect(reader.locator('#stamp')).toBeVisible()
  await reader.locator('#clear').click()
  await reader.locator('.first').click()
  await expect(reader.locator('#triangle')).toBeInViewport()
  expect((await g.stats()).time).toBe(paused.time)
  await close.click()
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  await g.reaches('home')
  if (browserName === 'chromium') expect(await page.evaluate(() => navigator.onLine)).toBe(false)
  await g.settle(.3)
  await g.tap('armillary')
  await g.reaches('armillary')
  await g.tap('orbit-back')
  await g.reaches('home')
  await g.tap('wiki')
  await expect(reader.locator('#q')).toBeVisible()
  await reader.locator('#mail a[href^="./#w="]').click()
  await g.reaches('armillary')
  await expect.poll(()=>g.peek()).toMatchObject({guest:true,test:true,lost:3})
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  g.clean()
})
