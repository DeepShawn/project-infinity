// A real second tab triggers the browser's visibility lifecycle. Keep
// this separate from headless throughput tests and scripted game events.
import { chromium } from '@playwright/test'
import assert from 'node:assert/strict'
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { tmpdir } from 'node:os'
import { createInterface } from 'node:readline'

// Playwright normally tells Chromium every tab has focus. Start a new
// throwaway profile owned by this test and leave tab focus to Chromium.
async function testTabs(run) {
  const profile = await mkdtemp(join(tmpdir(), 'infinity-visibility-'))
  const child = spawn(chromium.executablePath(), [
    '--no-first-run','--no-default-browser-check','--disable-dev-shm-usage',
    '--user-data-dir='+profile,'--remote-debugging-address=127.0.0.1',
    '--remote-debugging-port=0','--enable-unsafe-swiftshader',
    '--use-angle=swiftshader','--disable-background-networking',
    ...(process.env.INFINITY_TEST_NO_SANDBOX==='1'?['--no-sandbox']:[]),'about:blank'
  ],{stdio:['ignore','ignore','pipe']})
  const exited = once(child,'close').catch(()=>{})
  const lines = createInterface({input:child.stderr})
  let browser
  try {
    const url = await new Promise((resolve,reject)=>{
      const timer = setTimeout(()=>reject(Error('No local browser endpoint')),30_000)
      child.once('error',err=>{ clearTimeout(timer); reject(err) })
      child.once('exit',code=>{ clearTimeout(timer); reject(Error('Browser exited '+code)) })
      lines.on('line',s=>{
        const m=s.match(/^DevTools listening on (ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[\da-f-]+)$/i)
        if(m){clearTimeout(timer);resolve(m[1])}
      })
    })
    browser=await chromium.connectOverCDP(url,{noDefaults:true})
    const context=browser.contexts()[0]
    const page=context.pages()[0]||await context.newPage()
    await page.bringToFront()
    const session=await context.newCDPSession(page)
    await session.send('Emulation.setDeviceMetricsOverride',{mobile:true,width:390,height:844,deviceScaleFactor:1})
    await session.send('Emulation.setTouchEmulationEnabled',{enabled:true})
    await run(context,page,session)
  } finally {
    if(browser)await browser.close().catch(()=>{})
    if(child.exitCode===null && child.signalCode===null)child.kill('SIGTERM')
    const force=setTimeout(()=>child.kill('SIGKILL'),5000)
    await exited
    clearTimeout(force)
    lines.close()
    await rm(profile,{recursive:true,force:true,maxRetries:3})
  }
}

const [address, out] = process.argv.slice(2)
if (!address || !out) throw Error('node visibility.mjs <local-url> <proof-dir>')
const base = new URL(address)
assert.ok(['localhost','127.0.0.1'].includes(base.hostname) && base.pathname.endsWith('/'))
await mkdir(out, { recursive: true })
await testTabs(async (context,page,session) => {
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  page.setDefaultTimeout(60_000)
  const touches = []
  await page.addInitScript(() => {
    window.meterTouches = []
    const note = e => window.meterTouches.push({
      type:e.type, stamp:e.timeStamp, seen:performance.now(),
      id:e.pointerId, trusted:e.isTrusted, kind:e.pointerType
    })
    for (const name of ['pointerdown','pointerup','pointercancel']) {
      document.addEventListener(name, note, true)
    }
  })
  const read = () => page.evaluate(() => JSON.parse(window.infinity.game.peek()))
  const shown = name => page.waitForFunction(k => window.infinity?.frames > 3 && window.infinity.game.screen() === k, name)
  async function tap(name) {
    const handle = await page.waitForFunction(key => {
      const game = window.infinity.game
      const r = game.spot(key)
      if (!r || JSON.parse(game.stats()).transitioning) return null
      const time = JSON.parse(game.stats()).time
      const tag = key + JSON.stringify([...r].map(Math.round))
      if (window.lastButton?.tag !== tag) window.lastButton = {tag, time}
      return time > window.lastButton.time + 0.09 ? [...r] : null
    }, name)
    const [x,y,w,h] = await handle.jsonValue()
    await handle.dispose()
    // Send the second edge on the driver's clock. Waiting for the renderer
    // to acknowledge touchStart first can turn a tap into a hold for help.
    const down = session.send('Input.dispatchTouchEvent',{
      type:'touchStart', timestamp:Date.now()/1000, touchPoints:[{id:1,x:x+w/2,y:y+h/2}]
    })
    const up = new Promise(resolve => setTimeout(resolve,90)).then(() =>
      session.send('Input.dispatchTouchEvent',{type:'touchEnd',timestamp:Date.now()/1000,touchPoints:[]}))
    await Promise.all([down,up])
    const events = await page.evaluate(() => window.meterTouches.splice(0))
    console.log('Tap',name,JSON.stringify(events))
    assert.deepEqual(events.map(e=>e.type),['pointerdown','pointerup'])
    assert.ok(events.every(e=>e.trusted && e.kind==='touch' && e.id===events[0].id))
    const duration = events[1].stamp-events[0].stamp
    assert.ok(duration>0 && duration<600)
    touches.push({name,events})
  }
  async function openMeter() {
    await tap('set')
    await shown('settings')
    await tap('rates')
    await shown('rates')
  }
  const stamp = () => page.evaluate(() => ({
    when: performance.now(),
    submitted: JSON.parse(window.infinity.game.stats()).submitted,
    state: document.visibilityState,
  }))
  async function collect() {
    const before = await stamp()
    assert.equal(before.state, 'visible')
    await page.waitForFunction(n => {
      const count = JSON.parse(window.infinity.game.stats()).submitted
      return count >= n.submitted+6 && performance.now() >= n.when+1800
    }, before)
    return [before, await stamp()]
  }
  await page.goto(new URL('?gpu=webgl&tier=0', base).href)
  await shown('home')
  await openMeter()
  assert.deepEqual([(await read()).active,(await read()).seconds],[false,0])
  await tap('pace-toggle')
  await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).active)
  await tap('back')
  await shown('settings')
  await page.evaluate(() => {
    window.changes = []
    function watch(e) {
      window.changes.push({
        state:document.visibilityState, trusted:e.isTrusted, when:performance.now(),
        submitted: JSON.parse(window.infinity.game.stats()).submitted,
      })
    }
    document.addEventListener('visibilitychange', watch)
  })
  const start = await stamp()
  await tap('back')
  await shown('home')
  const first = await collect()
  const wiki = await context.newPage()
  await wiki.bringToFront()
  await wiki.goto(new URL('wiki.html#rates', base).href)
  await wiki.locator('#rates .path').waitFor({state:'visible'})
  await page.waitForFunction(() => document.hidden, undefined, {polling: 250})
  // Leave a gap much larger than the normal frame intervals. Waiting in
  // Node keeps this independent of browser timer throttling.
  await new Promise(resolve => setTimeout(resolve, 7500))
  const away = await stamp()
  await page.bringToFront()
  await page.waitForFunction(() => !document.hidden)
  await shown('home')
  const second = await collect()
  await openMeter()
  const end = await stamp()
  const changes = await page.evaluate(() => window.changes)
  const record = await read()
  const build = await page.evaluate(()=>window.infinity.build)
  const report = { schema:'infinity-visibility/1', build, start, first, away, second, end, changes, record, errors, touches }
  await writeFile(join(out,'visibility.json'), JSON.stringify(report,null,2)+'\n')
  await page.screenshot({path:join(out,'returned.png')})
  assert.deepEqual(errors,[])
  assert.ok(first[1].submitted>first[0].submitted && second[1].submitted>second[0].submitted)
  assert.deepEqual(changes.map(s=>[s.state,s.trusted]), [['hidden',true],['visible',true]])
  const [hide, show] = changes
  assert.equal(away.state,'hidden')
  assert.equal(away.submitted, hide.submitted)
  assert.equal(show.submitted, hide.submitted)
  const gap = show.when-hide.when
  assert.ok(gap>=7400)
  assert.ok(record.active && !record.bad && record.backend==='Gl' && record.scene==='home')
  assert.ok(record.seconds>=3 && record.seconds*1000<=end.when-start.when-gap)
  assert.ok(record.pictures>0 && record.pictures<=end.submitted-start.submitted)
  assert.ok(record.peak<gap*1000)
  console.log('Hidden',gap.toFixed(1),'ms, same submission',hide.submitted,
    'recorded',record.seconds,'s, largest foreground interval',record.peak,'us')
})
