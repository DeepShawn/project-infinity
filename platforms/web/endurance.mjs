// Drive the same public controls as a player. The lab owns the clock, collects
// frame submissions and produces the download. The runner only verifies it.
import { chromium, devices } from '@playwright/test'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const [site, request = '30', folder = 'test-results/endurance'] = process.argv.slice(2)
const minutes = Number(request)
if (!site || ![2, 10, 30].includes(minutes)) throw new Error('node endurance.mjs <site/> <2|10|30> <out>')
const url = new URL('lab.html?gpu=webgl', site)
if (!/^https?:$/.test(url.protocol)) throw new Error('需要 HTTPS 或本机 HTTP 服务')
await mkdir(folder, { recursive: true })
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--headless=new', '--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
})
const context = await browser.newContext({ ...devices['Pixel 7'], viewport: { width: 360, height: 720 }, deviceScaleFactor: 1 })
const page = await context.newPage()
page.setDefaultTimeout(120000)
const errors = []
page.on('pageerror', e => errors.push(e.message))
page.on('console', m => { if (m.type() === 'error') errors.push(m.text().slice(0, 300)) })
page.on('crash', () => errors.push('页面崩溃'))
try {
  const response = await page.goto(url.href)
  assert.equal(response?.status(), 200)
  await page.waitForFunction(() => window.lab?.done)
  const trials = await page.evaluate(() => window.lab.outcomes)
  assert.ok(trials.length >= 29 && trials.every(t => t.ok && t.same))
  await page.click('[data-minutes="' + minutes + '"]')
  const stage = page.locator('#stage')
  await stage.waitFor({ state: 'visible' })
  let count = 0
  // Persist an independent partial record in case the renderer is evicted.
  while (await stage.isVisible()) {
    await page.waitForFunction(n => window.lab.marks.length > n || document.querySelector('#stage').hidden, count, { timeout: 240_000 })
    const marks = await page.evaluate(() => window.lab.marks)
    if (marks.length === count) break
    count = marks.length
    const sample = marks.at(-1)
    console.log(count, sample.minute.toFixed(2), sample.view, sample.frames, sample.fps.toFixed(2), sample.memory)
    await writeFile(join(folder, 'partial.json'), JSON.stringify(marks))
  }
  await stage.waitFor({ state: 'hidden' })
  const save = page.waitForEvent('download')
  await page.click('#export')
  const filename = join(folder, 'report.json')
  await (await save).saveAs(filename)
  const data = JSON.parse(await readFile(filename, 'utf8'))
  assert.equal(data.schema, 'infinity-lab/1')
  assert.equal(data.quick, false)
  assert.equal(data.sessions.endurance.state, 'complete', data.sessions.endurance.detail)
  assert.equal(data.sessions.endurance.requestedMinutes, minutes)
  assert.ok(data.sessions.endurance.elapsed >= minutes * 60000)
  assert.ok(data.marks.length > 0 && data.marks.at(-1).minute >= minutes)
  assert.ok(data.trials.every(t => t.ok && t.same))
  const byView = new Map()
  for (const p of data.marks) {
    assert.ok(Number.isFinite(p.fps) && p.frames >= 2 && p.elapsed >= 11995 && Math.abs(1000 * p.frames / p.elapsed - p.fps) < 1e-6)
    assert.ok(0 < p.median && p.median <= p.slow && p.slow <= p.max && p.memory > 0)
    assert.equal(p.stall, Math.max(p.max, p.lead, p.tail))
    assert.ok(p.lead + p.tail + p.max <= p.elapsed + 0.1)
    assert.ok(Number.isSafeInteger(p.lensIdle) && p.lensIdle >= 0 && p.lensIdle < 120)
    assert.ok(Number.isSafeInteger(p.lensBytes) && p.lensBytes >= 0 && p.lensBytes % 4 === 0)
    for (const axis of [p.lensWidth, p.lensHeight]) assert.ok(Number.isSafeInteger(axis) && axis >= 0 && axis <= 16384)
    if (!p.lensBytes) assert.equal(p.lensIdle + p.lensWidth + p.lensHeight, 0)
    else assert.ok([4, 8].includes(p.lensBytes / (p.lensWidth * p.lensHeight)))
    if (p.view === '黑洞之宴') {
      assert.ok(p.lensWidth >= p.width && p.lensHeight >= p.height)
      assert.equal(p.lensIdle, 0)
    }
    if (!byView.has(p.view)) byView.set(p.view, [])
    byView.get(p.view).push(p)
  }
  if (minutes >= 10) assert.equal(byView.size, data.views.length)
  const details = await page.evaluate(() => document.querySelector('#words').textContent)
  const rows = [...byView.entries()].map(([view, a]) => {
    const q = a.reduce((s, p) => [s[0] + p.frames, s[1] + p.elapsed], [0, 0])
    const mib = p => (p.memory / 1048576).toFixed(1)
    return [view, a.length, q[0], (q[0] * 1000 / q[1]).toFixed(2), Math.max(...a.map(p => p.slow)).toFixed(1), Math.max(...a.map(p => p.stall)).toFixed(1), mib(a[0]), mib(a.at(-1)), Math.max(...a.map(p => p.lensBytes))].join(' | ')
  })
  const note = [
    '# 掌中无限 · 连续观测', '',
    'Chromium 触控视口 360 × 720，DPR 1，使用软件渲染。统计提交到图形接口的画面。Wasm 线性内存含已分配的空闲区，不含纹理。透镜副本另列各段末帧中最大的纹理有效字节数，不含驱动额外开销。实体手机的电量、热状态和显示刷新另测。', '',
    '场景 | 样本 | 画面 | 平均每秒提交 | 各段 P95 最大值（毫秒） | 最长等待（毫秒） | 首次 MiB | 末次 MiB | 透镜副本字节',
    '---|---:|---:|---:|---:|---:|---:|---:|---:', ...rows, '', details, '',
  ].join('\n')
  await writeFile(join(folder, 'summary.md'), note)
  console.log(data.build, data.marks.length, 'samples in', data.sessions.endurance.elapsed, 'ms')
  assert.deepEqual(errors, [])
} catch (e) {
  await page.screenshot({ path: join(folder, 'failure.png'), timeout: 8000 }).catch(() => {})
  await writeFile(join(folder, 'errors.json'), JSON.stringify([String(e), ...errors]))
  throw e
} finally {
  await browser.close()
}
