// Exercise the exact URL and its installed offline copy in a clean browser.
// Only navigate, read and touch. This script neither deploys nor uploads data.
import { chromium, devices } from '@playwright/test'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const [address, revision, out] = process.argv.slice(2)
if (!address || !revision || !out) throw new Error('node live.mjs <pages-url> <revision> <proof-dir>')
const url = new URL(address)
if (!url.pathname.endsWith('/')) url.pathname += '/'
if (url.hostname === 'localhost') url.search = '?sw=1'
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--headless=new', '--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
})
const result = { address: url.href, revision, browser: browser.version(), steps: [], errors: [], transport: [] }
const context = await browser.newContext({ ...devices['Pixel 7'], viewport: { width: 360, height: 720 }, deviceScaleFactor: 1 })
const page = await context.newPage()
page.setDefaultTimeout(90000)
page.on('pageerror', (e) => result.errors.push(e.message))
// Chromium restores the page's network state when an attached CDP session
// goes away. Reuse one session and keep it offline through the final reload.
const checks=new Set()
const unreachable=async key=>{
  const probe=new URL(url)
  probe.searchParams.set('offline-check',key)
  checks.add(probe.href)
  assert.equal(await page.evaluate(()=>navigator.onLine),false)
  const failure=page.waitForEvent('requestfailed',r=>r.method()==='HEAD'&&r.url()===probe.href)
  // The service worker only serves GET. HEAD must reach the network stack.
  const responded=await page.evaluate(href=>fetch(href,{method:'HEAD',cache:'no-store'}).then(()=>true,()=>false),probe.href)
  assert.equal(responded,false)
  const reason=(await failure).failure().errorText
  assert.equal(reason,'net::ERR_INTERNET_DISCONNECTED')
  result.transport.push({key,reason})
}
page.on('console',m=>{
  if(m.type()!=='error') return
  if(checks.has(m.location().url)&&m.text().includes('net::ERR_INTERNET_DISCONNECTED')) return
  result.errors.push(m.text().slice(0,340))
})
page.on('request', (r) => {
  if (!r.url().startsWith(url.origin + url.pathname) && !/^(data|blob):/.test(r.url())) result.errors.push('跨域或跨目录请求 ' + r.url())
})
await mkdir(out, { recursive: true })
const picture = async (name) => {
  // A control is laid out before the transition has fully uncovered it.
  if (['past','home','filter','offline','offline-route','offline-guest','offline-crystal','offline-impression',
    'offline-shadow-start','offline-shadow-paired','offline-shadow-finish',
    'offline-duet-post','offline-duet-reply','offline-duet-fork'].includes(name)) {
    const t = await page.evaluate(() => JSON.parse(window.infinity.game.stats()).time)
    const ready = name === 'home' ? Math.max(3.5, t + 1.2) : t + 0.75
    await page.waitForFunction(at => JSON.parse(window.infinity.game.stats()).time >= at, ready)
  }
  if (name !== 'lab') {
    await page.waitForFunction(() => JSON.parse(window.infinity.game.stats()).transitioning === false)
  }
  const state = await page.evaluate(() => ({
    page: location.pathname, screen: window.infinity?.game.screen(),
    transitioning: window.infinity && JSON.parse(window.infinity.game.stats()).transitioning,
    frames: window.infinity?.frames, online: navigator.onLine, time: performance.now(),
  }))
  if(name.startsWith('offline')) assert.equal(state.online,false,name)
  result.steps.push({ name, ...state })
  console.log(name, state)
  await page.screenshot({ path: join(out, name + '.png') })
}
const enter = async (screen) => {
  await page.waitForFunction(s => window.infinity?.game.screen() === s && window.infinity.frames > 3, screen)
  const build = await page.evaluate(() => window.infinity.build)
  assert.ok(build.endsWith(revision.slice(0, 7)), '服务端版本与期望提交不同 ' + build)
  result.build = build
}
const tap = async (name) => {
  const handle = await page.waitForFunction(id => {
    // The book freezes the activity clock until dismissed. Wait for the
    // underlying screen to finish its entrance BEFORE opening it. Waiting
    // inside picture() alone can deadlock on a fast tap during the fade.
    if (id === 'wiki' && JSON.parse(window.infinity.game.stats()).transitioning) return null
    const r = window.infinity.game.spot(id)
    return r ? [r[0] + r[2] / 2, r[1] + r[3] / 2] : null
  }, name)
  const [x, y] = await handle.jsonValue()
  assert.ok(x > 0 && y > 0 && x < 360 && y < 720, '触摸超出窗口')
  await page.touchscreen.tap(x, y)
}
try {
  const response = await page.goto(url.href, { waitUntil: 'domcontentloaded' })
  assert.equal(response?.status(), 200)
  await enter('home')
  await page.waitForFunction(() => navigator.serviceWorker.controller?.state === 'activated')
  const lettering = async () => {
    await page.waitForFunction(() => JSON.parse(window.infinity.game.stats()).characters > 1600)
    const proof = await page.evaluate(() => {
      const fonts=performance.getEntriesByType('resource').filter(r => /\/(opening|letters)-[\w-]+\.otf$/.test(new URL(r.name).pathname))
      const find = name => fonts.find(r => new URL(r.name).pathname.split('/').pop().startsWith(name+'-'))?.startTime
      return {opening:find('opening'), visible:performance.getEntriesByName('infinity-visible')[0]?.startTime,
        letters:find('letters'), characters:JSON.parse(window.infinity.game.stats()).characters}
    })
    assert.ok(proof.opening <= proof.visible && proof.visible <= proof.letters, '扩展字库提前加载 ' + JSON.stringify(proof))
    return proof
  }
  result.font = {initial: await lettering()}
  result.device = await page.evaluate(() => JSON.parse(window.infinity.game.stats()))
  await picture('home')
  // Read a real star cluster before the service worker repair / outage.
  // The accessibility target chooses one of the points in the displayed projection.
  {
    const map = () => page.evaluate(() => JSON.parse(window.infinity.game.peek()))
    await page.waitForFunction(() => window.infinity.game.spot('prism-find'))
    const opening = await map()
    assert.ok(opening.points.length > 1)
    await tap('prism-find')
    await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).ready === true)
    const destination = await map()
    assert.ok(destination.selected >= 0 && destination.planet.length > 0)
    assert.match(destination.surface, /^[a-f0-9]{16}$/)
    assert.notEqual(destination.surface, '0000000000000000')
    await picture('destination')
    await tap('prism-close')
    await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).selected === -1)
    result.chart = {opening, destination}
  }
  // This browser context is private to the test. Remove one delivered
  // file from its copy, then use the same controls as a player to mend it.
  const local = async n => {
    await page.waitForFunction(lost => {
      const e = window.infinity.page.edition()
      return e.ready > 0 && e.ready + lost === e.total && e.phase === (lost ? 'damaged' : 'ready')
    }, n)
    return page.evaluate(() => window.infinity.page.edition())
  }
  const installed = await local(0)
  assert.equal(installed.build, result.build)
  assert.equal(await page.evaluate(async () => {
    const scope = (await navigator.serviceWorker.ready).scope
    const keys = (await caches.keys()).filter(k => k.startsWith('project-infinity:' + scope + ':'))
    if (keys.length !== 1) return false
    return (await caches.open(keys[0])).delete('./OFL.txt')
  }), true)
  await tap('set')
  await enter('settings')
  await tap('offline')
  await enter('offline')
  const missing = await local(1)
  await tap('repair')
  const repaired = await local(0)
  assert.deepEqual(repaired, installed)
  await picture('repaired')
  await tap('back')
  await enter('settings')
  await tap('back')
  await enter('home')
  await tap('letter')
  await enter('letter')
  await tap('send-star')
  await enter('sandbox')
  await page.waitForFunction(() => !!window.infinity.game.spot('collect'))
  await picture('collision')
  await tap('collect')
  await enter('letter')
  const collected = await page.evaluate(() => JSON.parse(window.infinity.game.peek()))
  assert.equal(collected.stage, 1)
  assert.ok(Math.abs(collected.joules / 1e31 - 3.507171116) < 1e-5)
  result.joules = collected.joules
  await page.waitForFunction(() => !!window.infinity.game.spot('add-layer'))
  await picture('filter')
  const pad = await context.newCDPSession(page)
  await pad.send('Network.enable')
  await context.setOffline(true)
  await pad.send('Network.emulateNetworkConditions',{offline:true,latency:0,downloadThroughput:0,uploadThroughput:0})
  const cached = await page.reload()
  assert.equal(cached?.fromServiceWorker(), true, '未由离线缓存响应')
  await enter('home')
  const restored = await local(0)
  assert.deepEqual(restored, installed)
  assert.equal(await page.evaluate(async () => (await fetch('./OFL.txt')).ok), true)
  result.install = { installed, missing, repaired, restored }
  result.font.offline = await lettering()
  assert.equal(result.font.offline.characters, result.font.initial.characters)
  // The handbook is part of this installed edition. Open it in place,
  // not in a fresh browser that could accidentally read another version.
  {
    await tap('wiki')
    const book=page.frameLocator('dialog.handbook iframe')
    const q=book.locator('#q')
    await q.waitFor({state:'visible'})
    const stamp=()=>page.evaluate(()=>[window.infinity.frames,JSON.parse(window.infinity.game.stats()).time])
    const opened=await stamp()
    await q.fill('换手机')
    const match=await book.locator('article:visible').evaluateAll(items=>items.map(e=>e.id))
    assert.deepEqual(match,['carry'])
    await book.locator('#clear').tap()
    await book.locator('#map a[href="#rift"]').tap()
    const articles=await book.locator('article:visible').count()
    const stations=await book.locator('.stations a').count()
    const answers=await book.locator('details.answer[open]').count()
    assert.ok(articles>=80)
    assert.equal(stations,24)
    assert.equal(answers,0)
    assert.equal(await book.locator('#edition').textContent(),result.build)
    await book.locator('#rift .pin').tap()
    const bookmark=await book.locator('#bookmark').getAttribute('href')
    assert.equal(bookmark,'#rift')
    assert.equal(await book.locator('#rift .pin').getAttribute('aria-pressed'),'true')
    await picture('offline-wiki')
    const read=await stamp()
    assert.deepEqual(read,opened)
    await page.getByRole('button',{name:'返回游戏'}).tap()
    await page.waitForFunction(n=>window.infinity.frames>n,opened[0])
    result.wiki={match,articles,stations,answers,bookmark,opened,read,resumed:await stamp()}
  }
  // Rebuild the selected cluster without a network. Decide only from the
  // crossing counters, and read back the same evidence after scrubbing.
  {
    const read=()=>page.evaluate(()=>JSON.parse(window.infinity.game.peek()))
    const settled=async id=>page.waitForFunction(key=>
      !JSON.parse(window.infinity.game.stats()).transitioning && !!window.infinity.game.spot(key),id)
    await settled('prism-find')
    await tap('prism-find')
    await settled('prism-flow')
    const selected=await read()
    assert.ok(selected.ready)
    await tap('prism-flow')
    await enter('infall')
    await settled('flow-next')
    const first=await read()
    assert.equal(first.knot,selected.selected)
    assert.equal(first.surface,selected.surface)
    assert.deepEqual(first.counts,[0,0])
    assert.equal(first.tick,0)
    await picture('offline-stream')
    const stride=async prev=>{
      await tap('flow-next')
      await page.waitForFunction(t=>JSON.parse(window.infinity.game.peek()).tick>t,prev.tick)
      const state=await read()
      assert.ok(state.counts.every((x,i)=>x>=prev.counts[i] && x<=12))
      assert.notDeepEqual(state.counts,prev.counts)
      return state
    }
    const trace=[first]
    let proof=0
    for(let i=0;i<24&&!proof;i++){
      const state=await stride(trace.at(-1))
      trace.push(state)
      const [a,b]=state.counts
      proof=a===6 && b===6 ? 1 : Math.min(a,b)<6 && Math.max(a,b)>6 ? 2 : 0
    }
    assert.ok(proof)
    await tap(proof===1?'flow-together':'flow-apart')
    await settled('flow-sail')
    const saved=await read()
    assert.deepEqual(saved,{...trace.at(-1),result:proof,held:trace.at(-1).tick})
    const later=await stride(saved)
    assert.equal(later.held,saved.tick)
    await unreachable('stream')
    await tap('flow-then')
    await page.waitForFunction(t=>JSON.parse(window.infinity.game.peek()).tick===t,saved.tick)
    assert.deepEqual(await read(),saved)
    await picture('offline-stream-proof')
    result.infall={selected,trace,saved,later}
    await tap('back')
    await enter('home')
    await settled('prism-close')
    assert.equal((await read()).surface,selected.surface)
    await tap('prism-close')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).selected===-1)
  }
  // Sample a real offline interval. Only actual submissions on the home
  // screen contribute. Check the total against a separate renderer counter.
  {
    const stats=()=>page.evaluate(()=>JSON.parse(window.infinity.game.stats()))
    const meter=()=>page.evaluate(()=>JSON.parse(window.infinity.game.peek()))
    const expectControl=async (screen,id)=>{
      await enter(screen)
      await page.waitForFunction(k=>!JSON.parse(window.infinity.game.stats()).transitioning &&
        !!window.infinity.game.spot(k),id)
    }
    const openMeter=async()=>{
      await tap('set')
      await expectControl('settings','rates')
      await tap('rates')
      await expectControl('rates','pace-toggle')
    }
    await openMeter()
    const start=await meter()
    assert.deepEqual([start.active,start.seconds,start.bad],[false,0,false])
    await tap('pace-toggle')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).active===true)
    await tap('back')
    await expectControl('settings','back')
    const before=await stats()
    await tap('back')
    await expectControl('home','set')
    const marker=await stats()
    await page.waitForFunction(s=>JSON.parse(window.infinity.game.stats()).time>=s,marker.time+2.7)
    await openMeter()
    const after=await stats()
    const reading=await meter()
    assert.ok(reading.seconds>=2 && reading.pictures>0 && reading.pictures<=after.submitted-before.submitted)
    assert.equal(reading.scene,'home')
    assert.equal(reading.backend,marker.backend)
    assert.ok(reading.peak>0 && reading.slow<=reading.pictures)
    await picture('offline-rates')
    await tap('pace-toggle')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).active===false)
    await tap('pace-clear')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).confirm===true)
    await tap('pace-erase')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).seconds===0)
    const cleared=await meter()
    assert.deepEqual(cleared,start)
    result.rates={start,before:before.submitted,after:after.submitted,reading,cleared}
    await tap('back')
    await expectControl('settings','back')
    await tap('back')
    await expectControl('home','wiki')
  }
  // Follow the installed reader's actual link without replacing the game.
  // A subscriber can reconstruct the two paths from this evidence alone.
  {
    await tap('wiki')
    const book=page.frameLocator('dialog.handbook iframe')
    await book.locator('.lesson').tap()
    assert.equal(await book.locator('#twins .answer[open]').count(),0)
    await book.locator('#twins a[href^="./#w="]').tap()
    await enter('twins')
    const read=()=>page.evaluate(()=>JSON.parse(window.infinity.game.peek()))
    const start=await read()
    assert.deepEqual(start.next,[1,2,10,11,12,14,21,23])
    assert.equal(start.received,false)
    const trace=[]
    for(const [i,port] of [1,11,0,14,21,0].entries()){
      if(i===3){
        const angle=(await read()).angle
        await tap('twin-dock')
        await enter('righting')
        const entry=await read()
        assert.equal(entry.source,true)
        assert.equal(entry.target,angle)
        assert.equal(entry.limit,12)
        assert.equal(entry.solved,false)
        await picture('offline-bearing')
        const points=[]
        await tap('keel-hint')
        for(let n=0;n<entry.limit;n++){
          await page.waitForFunction(k=>{
            const r=JSON.parse(window.infinity.game.peek())
            return r.hint>=0 && r.path.length===k
          },n)
          const point=(await read()).hint
          await tap('keel-p:'+point)
          await page.waitForFunction(k=>{
            const r=JSON.parse(window.infinity.game.peek())
            return r.path.length===k && r.time===k
          },n+1)
          points.push(point)
        }
        const docked=await read()
        assert.deepEqual(docked.path,points)
        assert.equal(docked.area,7)
        assert.equal(docked.degrees,31.5)
        assert.ok(Math.abs(angle-docked.degrees)<.4)
        assert.ok(docked.home && docked.solved)
        await picture('offline-righting')
        await tap('keel-replay')
        await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).page==='Replay')
        await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).time>0)
        const replay=await read()
        assert.ok(Math.abs(replay.momentum[0]+replay.momentum[1])<1e-9)
        await tap('keel-return')
        await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).page==='Pilot')
        assert.deepEqual(await read(),docked)
        await tap('keel-leave')
        await enter('twins')
        await page.waitForFunction(()=>!JSON.parse(window.infinity.game.stats()).transitioning)
        assert.deepEqual(await read(),trace[2])
        result.righting={entry,points,docked,replay}
        await tap('twin-hint')
        await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).guide)
        await picture('twin-mirror')
      }
      if(i>=3)assert.equal((await read()).clue,port)
      await tap('twin-port:'+port)
      await page.waitForFunction(n=>{
        const s=JSON.parse(window.infinity.game.peek())
        return s.path.length===n && !s.moving
      },i+2)
      const now=await read()
      assert.equal(now.path.at(-1),port)
      assert.equal(now.solved,i===5)
      trace.push(now)
    }
    assert.ok(Math.abs(trace[2].angle-31.586338096528)<1e-9)
    assert.deepEqual(trace[2].blocked,[1,11])
    assert.equal(trace[5].angle,0)
    await picture('twin-home')
    result.twins={start,trace}
    await tap('twin-back')
    await enter('home')
  }
  await unreachable('twins')
  await tap('letter')
  await enter('letter')
  await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).stage === 1)
  await page.waitForFunction(() => !!window.infinity.game.spot('add-layer'))
  await picture('offline')
  const next = await page.reload()
  assert.equal(next?.fromServiceWorker(), true, '渡星入口未由离线缓存响应')
  await enter('home')
  await tap('harbor')
  await enter('harbor')
  const dial = async (index) => {
    await page.waitForFunction(expected => {
      const f = JSON.parse(window.infinity.game.peek())
      return f.time === 270 && (expected === null || f.index === expected)
    }, index)
  }
  await dial(null)
  await tap('ferry-rule')
  await dial(15)
  for (let index = 16; index <= 18; index++) {
    await tap('ferry-inc')
    await dial(index)
  }
  const preview = await page.evaluate(() => JSON.parse(window.infinity.game.peek()))
  assert.equal(preview.success, false)
  assert.equal(preview.ratio, 0)
  assert.equal(preview.passed, 0)
  await tap('ferry-launch')
  await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).success)
  const arrived = await page.evaluate(() => JSON.parse(window.infinity.game.peek()))
  assert.equal(arrived.hash, preview.target)
  assert.equal(arrived.passed, 1)
  assert.equal(arrived.line, 1)
  assert.equal(arrived.gate, 138)
  assert.equal(arrived.time, 270)
  result.ferry = { preview, arrived }
  await picture('offline-ferry')
  // A fourth-axis station should obtain three different images from one
  // orbit. No clocks, profile fields or orbit samples are set by this test.
  await tap('ferry-post')
  await enter('postlight')
  const read = () => page.evaluate(() => JSON.parse(window.infinity.game.peek()))
  const watch = (key, value) => page.waitForFunction(([k, v]) =>
    JSON.parse(window.infinity.game.peek())[k] === v, [key, value])
  await watch('task', 3)
  const own = await read()
  assert.equal(own.gate, arrived.gate)
  assert.equal(own.hash, arrived.hash)
  await tap('post-task:2')
  await watch('task', 2)
  const point = async (fraction) => {
    const [x, y, w, h] = await page.evaluate(() => [...window.infinity.game.spot('post-rule')])
    const pad = h * 6 / 40
    await page.touchscreen.tap(x + pad + (w - 2 * pad) * fraction, y + h / 2)
  }
  await point(32 / 36)
  await watch('angle', 160)
  const flat = await read()
  assert.equal(flat.ready, false)
  assert.ok(flat.spread > 12)
  await tap('post-axis:1')
  await watch('axis', 1)
  await point(17 / 24)
  await watch('w', 0.5)
  const forecast = await read()
  assert.ok(forecast.ready && !forecast.success && !forecast.passed && !forecast.received.length)
  await tap('post-launch')
  await watch('success', true)
  const focused = await read()
  assert.deepEqual(focused.received, [2, 0, 1])
  assert.equal(focused.passed, 4)
  assert.equal(focused.images.length, 3)
  assert.ok(Math.abs(focused.focus - 354.1726886) < 1e-6)
  assert.deepEqual(focused.images.map(Math.floor), [124, 200, 260])
  await picture('offline-post')
  await tap('post-image:2')
  await watch('selected', 2)
  await tap('post-visit')
  await enter('sandbox')
  const windowAtEmission = await read()
  assert.equal(windowAtEmission.tick, 263)
  assert.equal(windowAtEmission.active, 1)
  assert.equal(windowAtEmission.dim, 4)
  assert.equal(windowAtEmission.lever, 0)
  await picture('past')
  await tap('back')
  await enter('postlight')
  const record = await read()
  assert.equal(record.time, 260)
  assert.equal(record.hash, windowAtEmission.hash)
  result.post = { own, flat, forecast, focused, windowAtEmission, record }
  const copy = await page.reload()
  assert.equal(copy?.fromServiceWorker(), true, '光邮进度重开未命中缓存')
  await enter('home')
  await tap('harbor')
  await enter('harbor')
  await tap('ferry-post')
  await enter('postlight')
  await watch('passed', 4)
  await tap('post-back')
  await enter('harbor')
  await tap('ferry-back')
  await enter('home')
  await tap('rooms')
  await enter('atlas')
  await tap('room:17')
  await tap('enter')
  await enter('chamber')
  await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).tick > 4)
  // Try the directions from inside the room before starting the ruler.
  // The station article pinned at the start must remain the bookmark.
  {
    // The guide suspends rendering. Complete the room's fade-in before
    // suspending, so a screenshot never waits on an intentionally frozen fade.
    await page.waitForFunction(()=>!JSON.parse(window.infinity.game.stats()).transitioning)
    await tap('pause')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).paused)
    const held=await read()
    assert.equal(held.level,'换尺')
    await tap('room-wiki')
    const book=page.frameLocator('dialog.handbook iframe')
    const article=book.locator('#room-spindle')
    const heading=article.locator('h3')
    await heading.waitFor()
    await book.locator('html.inside').waitFor()
    assert.equal(await book.locator('#bookmark').getAttribute('href'),'#rift')
    assert.equal(await book.locator('details[open]').count(),0)
    assert.equal(await heading.evaluate(el=>el.getBoundingClientRect().top>=0 &&
      el.getBoundingClientRect().bottom<=el.ownerDocument.defaultView.innerHeight),true)
    await article.locator('details:not(.answer) summary').tap()
    await article.locator('details:not(.answer) p').waitFor({state:'visible'})
    assert.equal(await article.locator('.answer[open]').count(),0)
    await picture('offline-chamber-guide')
    await page.getByRole('button',{name:'返回游戏'}).tap()
    await page.locator('dialog.handbook').waitFor({state:'detached'})
    const back=await read()
    assert.deepEqual(back,held)
    result.roomGuide={article:'room-spindle',held,back}
    // The solver, the recording and the controls must all work offline.
    await tap('lesson')
    await enter('relay')
    const cue = n => page.waitForFunction(k=>{
      const a=JSON.parse(window.infinity.game.peek())
      return a.lesson && a.ready && a.cue===k && !JSON.parse(window.infinity.game.stats()).transitioning
    },n)
    await cue(0)
    const start=await read()
    assert.equal(start.level,held.level)
    assert.equal(start.played,30)
    assert.equal(start.stops,3)
    await picture('offline-lesson')
    // A real single contact opens the practice chapter in this already
    // offline, paused projection. Closing it must not start the film.
    {
      const point=await page.waitForFunction(()=>{
        const box=window.infinity.game.spot('back')
        if (box) return {id:1,x:box[0]+box[2]/2,y:box[1]+box[3]/2}
      })
      const xy=await point.jsonValue()
      // Reuse the input session that owns the offline network emulation.
      // Detaching a second Chromium debugger here can bring the page online.
      await pad.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[xy]})
      await page.waitForTimeout(900)
      await picture('offline-field-hold')
      await pad.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
      await book.locator('html.inside').waitFor()
      const title=book.locator('#practice h3')
      await title.waitFor()
      assert.ok(await title.evaluate(el=>{
        const box=el.getBoundingClientRect()
        return box.top>=0 && box.bottom<=el.ownerDocument.defaultView.innerHeight
      }))
      assert.equal(await book.locator('details[open],a[href^="./#w="],a[href="./lab.html"]').count(),0)
      assert.equal(await book.locator('#bookmark').getAttribute('href'),'#rift')
      const before=await page.evaluate(()=>window.infinity.frames)
      const frozen=await read()
      await picture('offline-field-page')
      await unreachable('field')
      await page.waitForTimeout(225)
      assert.equal(await page.evaluate(()=>window.infinity.frames),before)
      assert.deepEqual(frozen,start)
      await page.getByRole('button',{name:'返回游戏'}).tap()
      await page.locator('dialog.handbook').waitFor({state:'detached'})
      await page.waitForFunction(k=>window.infinity.frames>k,before)
      const resumed=await read()
      assert.deepEqual(resumed,frozen)
      result.field={article:'practice',frozen,resumed}
    }
    await tap('show-step')
    await cue(1)
    const second=await read()
    assert.equal(second.played,71)
    assert.notEqual(second.hash,start.hash)
    await tap('step-back')
    await cue(0)
    assert.deepEqual(await read(),start)
    await tap('take')
    await enter('chamber')
    const pausedRoom=()=>page.waitForFunction(()=>{
      const a=JSON.parse(window.infinity.game.peek())
      return a.paused && !JSON.parse(window.infinity.game.stats()).transitioning
    })
    await pausedRoom()
    const trial=await read()
    assert.ok(trial.guest)
    assert.ok(!trial.done)
    assert.equal(trial.hash,start.hash)
    assert.equal(trial.tick,start.tick)
    await picture('offline-trying')
    await tap('m4')
    await pausedRoom()
    await page.waitForFunction(()=>!JSON.parse(window.infinity.game.peek()).guest)
    await pausedRoom()
    const returned=await read()
    assert.deepEqual(returned,held)
    result.lesson={start,second,trial,returned}
    await tap('m0')
    await page.waitForFunction(t=>JSON.parse(window.infinity.game.peek()).tick>t,held.tick)
  }
  await tap('ruler')
  const survey = (key, value) => page.waitForFunction(([k, v]) =>
    JSON.parse(window.infinity.game.peek()).meter?.[k] === v, [key, value])
  await survey('station', 0)
  const first = await read()
  assert.equal(first.level, '换尺')
  assert.equal(first.meter.horizon, 12)
  assert.equal(first.meter.met, false)
  const soundings=async (frame,expected,shot)=>{
    await tap('ruler-knock')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.mark===0)
    const a=(await read()).meter.ear
    assert.deepEqual(a.length.map(d=>Math.round(d*1e5)/1e5),expected)
    a.time.forEach((t,i)=>assert.ok(Math.abs(t*343-expected[i])<1e-5))
    if(shot){
      await tap('knock-speed')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.stretch>1)
      assert.ok(Math.abs((await read()).meter.ear.stretch-Math.min(24,1.45/a.time.at(-1)))<1e-7)
      await tap('knock-fire')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.pulses===1)
      await picture(shot)
    }
    if (shot === 'offline-short') {
      // Keep one route and turn the receiver on the stopped ruler.
      await tap('knock-speed')
      await tap('knock-rows')
      await page.waitForFunction(()=>{
        const ear=JSON.parse(window.infinity.game.peek()).meter?.ear
        return ear?.solo===3 && ear.yaw===0 && ear.pulses===2 && ear.stretch===1
      })
      const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('knock-map')])
      await unreachable('ear-start')
      const finger=async(type,u)=>pad.send('Input.dispatchTouchEvent',{type,touchPoints:
        u===null?[]:[{x:x+w*u,y:y+.5*h,id:1}]})
      await finger('touchStart',.25)
      await finger('touchMove',.75)
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.yaw===90)
      await finger('touchEnd',null)
      await unreachable('ear-end')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.pulses===3)
      const side=(await read()).meter.ear
      assert.deepEqual(side.length,a.length)
      assert.deepEqual(side.time,a.time)
      assert.deepEqual(side.image,a.image)
      assert.equal(side.yaw,90)
      assert.equal(side.solo,3)
      assert.equal(side.pan[1],-1)
      assert.equal(side.pan[2],1)
      await picture('offline-turned')
    }
    const ear=(await read()).meter.ear
    if(shot==='offline-short'){
      await tap('sonar')
      await enter('sonar')
      await watch('stage',0)
      await tap('ear-stage:2')
      await watch('stage',2)
      await tap('ear-pick:6')
      await watch('mask',64)
      await tap('ear-pick:7')
      await watch('mask',192)
      const flat=await read()
      assert.equal(flat.groups,36)
      assert.equal(flat.twins,45)
      assert.deepEqual(flat.time[0],flat.time[1])
      assert.deepEqual(flat.sites[0].slice(0,3),flat.sites[1].slice(0,3))
      assert.deepEqual(flat.sites.map(s=>s[3]).sort(),[-1,1])
      await picture('offline-mirror')
      await tap('ear-change')
      await watch('turn',true)
      const folded=await read()
      assert.deepEqual(folded.sites,flat.sites)
      assert.equal(folded.groups,81)
      assert.equal(folded.clear,81)
      assert.notDeepEqual(folded.time[0],folded.time[1])
      await tap('ear-save')
      await watch('marked',true)
      await picture('offline-direction')
      // Locate the hidden tap using only the two visible clocks. Intersect
      // the straight image segment with each mouth and add the two lengths.
      await unreachable('sonar-before')
      await tap('ear-hunt')
      const huntIs=(key,value)=>page.waitForFunction(([k,v])=>
        JSON.parse(window.infinity.game.peek()).hunt?.[k]===v,[key,value])
      await huntIs('round',1)
      const signal=await read()
      assert.deepEqual(signal.sites,[[0,0,0,0]])
      assert.equal(signal.playing,0)
      const receiver=([x,y,z,w],sign)=>{
        const a=sign*2,b=-a,h=sign*1.5
        const first=(depth,scale,dx,dy,dw,far)=>{
          const k=depth/(depth+far/scale)
          const p=a+(dx/scale-a)*k,q=b+(dy/scale-b)*k,r=dw/scale*k
          if(Math.max(Math.abs(p),Math.abs(q),Math.abs(r))>2.5)return Infinity
          return Math.hypot(depth,p-a,q-b,r)+Math.hypot(far,dx-scale*p,dy-scale*q,dw-scale*r)
        }
        const meters=Math.min(first(6+h,1,-x,y,w,4+z),first(6-h,.5,z,y,-x,4-w))
        return Math.round(4000*meters/343)
      }
      /** @returns {[number, number, number, number]} */
      const positionAt=i=>{
        const digit=q=>Math.floor(i/q)%3-1
        return [digit(1),digit(3),digit(9),digit(27)]
      }
      const options=Array.from({length:81},(_,i)=>positionAt(i))
      const times=([x,y,z,w])=>[0,0,0,0,0,0,...[1,-1].map(k=>receiver([x,y,z,w],k))]
      const targets=options.filter(q=>times(q).every((v,i)=>v===signal.time[0][i]))
      assert.equal(targets.length,1)
      await tap('ear-light:6')
      await huntIs('filter',6)
      const lit=options.filter(q=>receiver(q,1)===signal.time[0][6])
      assert.equal((await read()).hunt.lit,lit.length)
      await picture('offline-incoming')
      const position=[0,0,0,0]
      for(const [index,v] of targets[0].entries()) {
        while(position[index]!==v) {
          await tap('ear-axis:'+index)
          position[index]=position[index]===1?-1:position[index]+1
          await page.waitForFunction(pos=>JSON.parse(window.infinity.game.peek())
            .sites[0].every((value,j)=>pos[j]===value),position)
        }
      }
      await tap('ear-sound:1')
      await watch('playing',1)
      await tap('ear-check')
      await huntIs('verdict',1)
      const solved=await read()
      assert.deepEqual(solved.sites,targets)
      assert.deepEqual(solved.time,[signal.time[0],signal.time[0]])
      assert.equal(solved.hunt.attempts,1)
      await picture('offline-located')
      await tap('ear-check')
      await huntIs('round',2)
      const second=await read()
      assert.notDeepEqual(second.time[0],signal.time[0])
      assert.deepEqual(second.time[1],signal.time[0])
      await tap('ear-leave')
      await watch('hunt',null)
      await unreachable('sonar-after')
      assert.equal((await read()).marked,true)
      result.sonar={flat,folded,book:(await read()).book,signal,solved,second}
      await tap('ear-back')
      await enter('chamber')
      await page.waitForFunction(()=>!!JSON.parse(window.infinity.game.peek()).meter?.ear)
    }
    await tap('knock-back')
    await survey('ear',null)
    const original=await read()
    assert.equal(original.hash,frame.hash)
    assert.equal(original.tick,frame.tick)
    return ear
  }
  const short=await soundings(first,[0,8,8,16,16],'offline-short')
  assert.deepEqual(short.image.slice(1,3).sort((a,b)=>a-b),[6,12])
  await tap('ruler-port:0')
  await survey('selected', 0)
  await tap('ruler-port:3')
  await survey('kind', 'wall')
  const cut = await read()
  assert.deepEqual(cut.meter.links, [3, -1, -1, 0])
  const broken=await soundings(cut,[0],null)
  await tap('ruler-port:2')
  await survey('selected', 2)
  await tap('ruler-port:1')
  await survey('period', 2)
  const closed = await read()
  assert.deepEqual(closed.meter.path, [0, 2, 0])
  assert.equal(closed.meter.horizon, 16)
  assert.equal(closed.meter.ratio, 4)
  assert.equal(closed.meter.met, true)
  const long=await soundings(closed,[0,22,22,44,44],'offline-long')
  result.knock={short,broken,long}
  await tap('ruler-stamp')
  await survey('stamped', true)
  const stamped = await read()
  assert.equal(stamped.tick, first.tick + 3)
  assert.equal(stamped.meter.count, 1)
  result.ruler = { first, cut, closed, stamped }
  await picture('offline-ruler')

  // Compose and mail a new challenge on the installed, disconnected copy.
  // Reopen it from the address in the same context. Progress must not travel with it.
  assert.equal((await page.reload())?.fromServiceWorker(), true)
  await enter('home')
  await tap('rooms')
  await enter('atlas')
  await tap('loom')
  await enter('loom')
  await tap('loom-more:0')
  await watch('goal', 20.14286)
  const draft = await read()
  assert.deepEqual(draft.lengths, [5, 7, 10])
  assert.equal(draft.tested, false)
  await picture('offline-loom')
  await tap('loom-play')
  await enter('chamber')
  await page.waitForFunction(() => JSON.parse(window.infinity.game.peek()).tick > 4)
  await tap('ruler')
  await survey('station', 0)
  const loose = await read()
  assert.equal(loose.meter.horizon, 15)
  for (const [a,b] of [[0,3],[2,5],[4,1]]) {
    await tap('ruler-port:' + a)
    await survey('selected', a)
    await tap('ruler-port:' + b)
    await page.waitForFunction(([i,j]) => JSON.parse(window.infinity.game.peek()).meter.links[i] === j, [a,b])
  }
  await survey('met', true)
  const loop = await read()
  assert.equal(loop.tick, loose.tick + 3)
  assert.deepEqual(loop.meter.path, [0,2,4,0])
  assert.ok(Math.abs(loop.meter.horizon - 141 / 7) < 1e-8)
  assert.equal(loop.meter.ratio, 8)
  await picture('offline-three')
  await tap('ruler-stamp')
  await survey('stamped', true)
  await tap('ruler-stamp')
  await watch('meter', null)
  await unreachable('touch')
  const stick = (type, y) => pad.send('Input.dispatchTouchEvent', {
    type, touchPoints: type === 'touchEnd' ? [] : [{id:1, x:76, y}],
  })
  await stick('touchStart',562)
  try {
    await stick('touchMove',432)
    await watch('done', true)
  } finally {
    await stick('touchEnd',0)
  }
  await tap('next')
  await enter('loom')
  await watch('tested', true)
  const tested = await read()
  await tap('loom-send')
  const download = page.waitForEvent('download')
  await tap('loom-file')
  const envelope = await download
  assert.equal(envelope.suggestedFilename(), 'three-halls.infinity')
  const bytes = await readFile(await envelope.path())
  assert.equal(bytes.length, 24)
  const code = bytes.toString('base64url')
  assert.equal(code, '4oieQwExXjHEDQ0BV0VGVAcBBQcKzvh6')
  const link = new URL(url)
  link.hash = 'w=' + code
  // A fragment-only navigation would stay in the author's document.
  await page.goto('about:blank')
  const visit = await page.goto(link.href, { waitUntil: 'domcontentloaded' })
  assert.equal(visit?.fromServiceWorker(), true)
  await enter('loom')
  await watch('guest', true)
  const guest = await read()
  assert.equal(guest.tested, false)
  assert.equal(guest.wire, undefined)
  assert.equal(guest.goal, draft.goal)
  assert.deepEqual(guest.lengths, draft.lengths)
  await page.waitForFunction(() => !!window.infinity.game.spot('loom-play'))
  result.loom = {draft, loose, loop, tested, code, guest}
  await picture('offline-guest')

  {
    await page.goto('about:blank')
    const chart = await page.goto(url.href, {waitUntil: 'domcontentloaded'})
    assert.equal(chart?.fromServiceWorker(), true)
    await enter('home')
    await tap('rooms')
    await enter('atlas')
    await tap('beacon')
    await enter('beacon')
    await watch('ready', true)
    const survey = await read()
    assert.equal(survey.block, 'flood')
    assert.equal(survey.tiles, 64)
    await picture('offline-survey')
    const departure = async minute => {
      // Undo can finish during the frame in which the dial was hidden.
      // Read both the new minute range and its hit box in the same frame.
      const point = await page.waitForFunction(target => {
        const g = window.infinity.game
        const box = g.spot('beacon-time')
        if (!box) return null
        const [x, y, w, h] = box
        const a = JSON.parse(g.peek()).range[0]
        return [x + w * (target - a)/(810 - a), y + 0.5 * h]
      }, minute)
      const [x, y] = await point.jsonValue()
      await point.dispose()
      await page.touchscreen.tap(x, y)
      await page.waitForFunction(target => Math.abs(JSON.parse(window.infinity.game.peek()).depart-target)<=2, minute)
      for (let k = 0; k < 2; k++) {
        const before = (await read()).depart
        if (before === minute) break
        await tap(before < minute ? 'beacon-more' : 'beacon-less')
        await page.waitForFunction(t => JSON.parse(window.infinity.game.peek()).depart!==t, before)
      }
      await watch('depart', minute)
    }
    const sail = async (minute, leg) => {
      await departure(minute)
      await watch('block', 'clear')
      await tap('beacon-sail')
      await watch('leg', leg)
      return read()
    }
    const shore = await sail(420, 1)
    await departure(712)
    await watch('block', 'arch')
    const obstruction = await read()
    await tap('beacon-sail')
    await watch('stopped', true)
    const struck = await read()
    assert.equal(struck.now, obstruction.tick)
    assert.deepEqual(struck.starts, [420, 0, 0])
    await picture('offline-arch')
    await tap('beacon-backtime')
    await watch('paused', true)
    const beforeArch = await read()
    assert.equal(beforeArch.now, struck.now-20)
    await tap('beacon-undo')
    await watch('moving', false)
    const bridge = await sail(687, 2)
    await departure(738)
    await watch('block', 'sun')
    await departure(761)
    await watch('block', 'dark')
    const beacon = await sail(746, 3)
    assert.deepEqual(beacon.starts, [420, 687, 746])
    assert.equal(beacon.now, 3104)
    assert.ok(beacon.light >= 0 && beacon.light < Math.sin(Math.PI / 45))
    assert.ok(beacon.tide - beacon.bed >= 1.5)
    result.beacon = {survey, shore, obstruction, struck, beforeArch, bridge, beacon}
    await picture('offline-beacon')
    await tap('beacon-land')
    await enter('explore')
    await watch('solid', true)
    const coast = await read()
    assert.equal(coast.beacon, true)
    assert.equal(coast.name, '岫舟丙')
    assert.ok(coast.feet && Math.abs(coast.tide - beacon.tide) < 0.45)
    await page.waitForFunction(h => JSON.parse(window.infinity.game.peek()).tide > h + .002, coast.tide)
    result.beacon.coast = coast
    await picture('offline-coast')
    await tap('back')
    await enter('beacon')
    await watch('now', 3104)
  }
  {
    const returnToSky = async () => {
      const reload = await page.reload({waitUntil: 'domcontentloaded'})
      assert.equal(reload?.fromServiceWorker(), true)
      await enter('home')
      await tap('rooms')
      await enter('atlas')
      await tap('umbra')
      await enter('umbra')
      await watch('ready', true)
      return read()
    }
    const past = await returnToSky()
    assert.deepEqual(past.works, [1, 1, 0])
    assert.equal(past.light[2], -1)
    await picture('offline-lost')
    await tap('sky-book')
    await watch('pair', true)
    await tap('west')
    await watch('mask', 4)
    const twins = await read()
    assert.deepEqual(twins.works, [1, 3, 2])
    const point = await page.waitForFunction(() => {
      const box = window.infinity.game.spot('sky-time')
      if (box) return [box[0] + box[2] * 439/720, box[1] + box[3]/2]
    })
    const [skyX,skyY] = await point.jsonValue()
    await page.touchscreen.tap(skyX,skyY)
    await point.dispose()
    await page.waitForFunction(() => Math.abs(JSON.parse(window.infinity.game.peek()).time - 439) <= 2)
    for (let i = 0; i < 2; i++) {
      const t = (await read()).time
      if (t === 439) break
      await tap(t < 439 ? 'sky-plus' : 'sky-minus')
      await page.waitForFunction(v => JSON.parse(window.infinity.game.peek()).time !== v, t)
    }
    await watch('time', 439)
    await watch('match', true)
    await tap('sky-shot')
    await watch('captured', true)
    const plate = await read()
    assert.ok(Math.abs(plate.light[0] - 0.77363485) < 1e-7 && plate.light[1] === 1 && Math.abs(plate.light[2] - 0.76735562) < 1e-7)
    await picture('offline-eclipse')
    const recalled = await returnToSky()
    for (const k of ['time', 'light', 'works', 'mask', 'pair', 'captured', 'match', 'names']) assert.deepEqual(recalled[k], plate[k])
    result.umbra = {past, twins, plate, recalled}
    await picture('offline-negative')
    // Walk to the site of the original instrument, use the actual street clock,
    // and check the separate half-sun album across an offline restart.
    await tap('day-book')
    await watch('dayBook',true)
    await tap('sun-west')
    await enter('explore')
    await watch('solid',true)
    const street=await read()
    assert.equal(street.day.open,true)
    assert.equal(street.day.second,439)
    assert.ok(street.day.area>0.74 && street.day.area<0.80)
    await picture('offline-day-start')
    await tap('sun-view')
    await page.waitForFunction(()=>!JSON.parse(window.infinity.game.peek()).day.lens)
    await picture('offline-day-street')
    await tap('sun-view')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).day.lens)
    for(let i=440;i<=445;i++){
      await tap('sun-more')
      await page.waitForFunction(t=>JSON.parse(window.infinity.game.peek()).day.second===t,i)
    }
    const half=(await read()).day
    assert.ok(half.take && !half.run && half.area>=.485 && half.area<=.515)
    await picture('offline-day-half')
    await tap('sun-take')
    await enter('umbra')
    await watch('dayBook',true)
    const kept=await read()
    assert.deepEqual(kept.prints,[-1,-1,445])
    await picture('offline-day-prints')
    const revisited=await returnToSky()
    assert.deepEqual(kept.prints,revisited.prints)
    assert.equal(revisited.damaged,false)
    assert.equal(revisited.captured,true)
    assert.equal(revisited.time,439)
    result.dayfall={first:street.day,half,kept,revisited}
    await unreachable('dayfall')
  }
  {
    // The message is a recipe for reproducing a solid. Leave the original
    // album in place, and use only the downloaded bytes for the reader.
    await page.goto('about:blank')
    const desk = await page.goto(url.href, { waitUntil: 'domcontentloaded' })
    assert.equal(desk?.fromServiceWorker(), true)
    await enter('home')
    await tap('rooms')
    await enter('atlas')
    await tap('imprint')
    await enter('imprint')
    const first = await read()
    assert.deepEqual(first.degrees, [-30,0,0])
    assert.ok(first.gaps[1] < 1e-10 && first.gaps[0] > 0.04 && first.gaps[2] > 0.10)
    await tap('cast-check')
    await watch('focus', 2)
    await picture('offline-impression')
    const turn = async (axis, degrees) => {
      const last = (await read()).degrees[axis]
      assert.equal(Math.abs(degrees-last), 15)
      await tap((degrees > last ? 'cast-up:' : 'cast-down:') + axis)
      await page.waitForFunction(([i,v]) => JSON.parse(window.infinity.game.peek()).degrees[i] === v, [axis, degrees])
    }
    for (const angle of [-15,0,15,30]) await turn(0,angle)
    await watch('exact', true)
    await tap('cast-check')
    await watch('count', 1)
    await tap('cast-close')
    await watch('view','Desk')
    await tap('cast-design')
    await watch('mode','design')
    await tap('cast-next')
    await watch('stone','正十六胞体')
    await turn(0,30)
    await turn(2,15)
    const author = await read()
    await tap('cast-check')
    await watch('view','Export')
    const posted = page.waitForEvent('download')
    await tap('cast-file')
    const file = await posted
    assert.equal(file.suggestedFilename(), 'impressions.infinity')
    const imprint = await readFile(await file.path())
    assert.equal(imprint.length,97)
    assert.ok(imprint.includes(Buffer.from('CAST')) && !imprint.includes(Buffer.from('TURN')))
    await writeFile(join(out,'impressions.infinity'),imprint)
    const question = new URL(url)
    question.hash='w='+imprint.toString('base64url')
    await page.goto('about:blank')
    const guestPage = await page.goto(question.href, {waitUntil:'domcontentloaded'})
    assert.equal(guestPage?.fromServiceWorker(), true)
    await enter('imprint')
    const reader = await read()
    assert.ok(reader.mode === 'guest' && !reader.exact && reader.stone === author.stone)
    assert.deepEqual(reader.degrees,[0,0,0])
    await picture('offline-crystal')
    await turn(0,15)
    await turn(0,30)
    await turn(1,-15)
    await turn(2,15)
    await watch('exact',true)
    const restored = await read()
    assert.deepEqual(restored.degrees,author.degrees)
    assert.deepEqual(restored.faces,author.faces)
    await tap('cast-check')
    await watch('view','Success')
    await picture('offline-recut')
    result.facets = {first, author, reader, restored, code:imprint.toString('base64url')}
  }
  {
    // Open the chamber from the installed copy. Compare the timing of
    // the first strike, the repeated signal and the physical latch.
    await page.goto('about:blank')
    const room = await page.goto(url.href, { waitUntil: 'domcontentloaded' })
    assert.equal(room?.fromServiceWorker(), true)
    await enter('home')
    await tap('rooms')
    await enter('atlas')
    await tap('room:18')
    await tap('enter')
    await enter('chamber')
    await tap('chime')
    const untilBeat = (beat) => page.waitForFunction(b => {
      const c = JSON.parse(window.infinity.game.peek()).chime
      return c?.visible && c.beat === b && c.pending === 0
    }, beat)
    await untilBeat(0)
    const start = await read()
    assert.equal(start.chime.started,false)
    assert.deepEqual(start.chime.periods,[3,4])
    await tap('beat-key:0')
    await untilBeat(1)
    await tap('beat-key:1')
    await untilBeat(2)
    const tuned = await read()
    assert.deepEqual(tuned.chime.keys,[0,1])
    assert.equal(tuned.chime.meeting,9)
    assert.equal(tuned.chime.open,false)
    await picture('offline-chime')
    await tap('beat-window')
    await untilBeat(10)
    const opened = await read()
    assert.equal(opened.tick-start.tick,180)
    assert.equal(opened.chime.open,true)
    assert.equal(opened.done,false)
    await tap('beat-return')
    await watch('paused',false)
    await picture('offline-bell')
    result.chime = {start,tuned,opened}
  }
  {
    // The receiver has to measure the orbit again. No observed value
    // or notebook entry is present in the downloaded card.
    await page.goto('about:blank')
    const visit = await page.goto(url.href, {waitUntil:'domcontentloaded'})
    assert.equal(visit?.fromServiceWorker(),true)
    await enter('home')
    await tap('table')
    await enter('sandbox')
    await tap('axiom')
    await enter('axiom')
    await watch('tick',240)
    const centre = await read()
    assert.ok(centre.point===24 && centre.holds && centre.done===0)
    assert.deepEqual(centre.facts,[1081,691,1014,3])
    await picture('offline-axiom')
    for(const point of [23,22,21]) {
      await tap('proof-minus:0')
      await watch('point',point)
    }
    await watch('holds',false)
    const original = await read()
    assert.deepEqual(original.facts,[1383,435,1030,3])
    await tap('proof-verify')
    await watch('done',1)
    await tap('proof-reply')
    const mailed = page.waitForEvent('download')
    await tap('proof-file')
    const file = await mailed
    assert.equal(file.suggestedFilename(),'counterexample.infinity')
    const note = await readFile(await file.path())
    assert.equal(note.length,22)
    assert.ok(note.includes(Buffer.from('AXIO')))
    await writeFile(join(out,'counterexample.infinity'),note)
    const receipt = new URL(url)
    receipt.hash='w='+note.toString('base64url')
    await page.goto('about:blank')
    const inbox = await page.goto(receipt.href, {waitUntil:'domcontentloaded'})
    assert.equal(inbox?.fromServiceWorker(),true)
    await enter('axiom')
    await watch('tick',240)
    const reader = await read()
    assert.ok(reader.point===21 && reader.witness===21 && reader.mode==='guest' && reader.tested===1)
    assert.equal(reader.holds,false)
    assert.equal(reader.law,original.law)
    assert.deepEqual(reader.facts,original.facts)
    await picture('offline-disproof')
    result.axiom = {centre,original,reader}
  }
  {
    await page.goto('about:blank')
    const home = await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(home?.fromServiceWorker(),true)
    await enter('home')
    await tap('braid')
    await enter('braid')
    await watch('loaded',true)
    const route = await read()
    assert.equal(route.point,21)
    assert.deepEqual(route.marks,[true,true,false])
    assert.equal(route.inside,false)
    await picture('offline-route')
    await tap('phase-sea')
    await enter('ripple')
    await watch('tick',192)
    const calm=await read()
    assert.equal(calm.phase,0)
    assert.equal(calm.solved,false)
    const wavePhase=async(mark)=>{
      const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('wave-phase')])
      await page.touchscreen.tap(x+w*mark/23,y+h/2)
      await watch('phase',mark)
    }
    await wavePhase(12)
    const node=await read()
    assert.deepEqual(node.lights,[0,31])
    await tap('wave-print')
    await watch('done',1)
    await watch('cursor',192)
    await picture('offline-ripple')
    await tap('wave-prev')
    await watch('room',2)
    await watch('tick',192)
    const sealed=await read()
    assert.deepEqual(sealed.lights,[null,null])
    assert.equal(sealed.solved,false)
    await tap('wave-port:3')
    await watch('port',3)
    await wavePhase(20)
    await watch('cursor',192)
    const crossing=await read()
    assert.deepEqual(crossing.lights,[7,189])
    assert.equal(crossing.solved,true)
    await picture('offline-folded-sea')
    result.ripple={calm,node,sealed,crossing}
    await tap('reverse')
    await enter('undertow')
    await watch('room',0)
    await watch('tick',144)
    await tap('return-end')
    const chooseTower=async(i)=>{
      const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('return-grid')])
      await page.touchscreen.tap(x+w*(i%5+0.5)/5,y+h*(Math.floor(i/5)+0.5)/7)
      await watch('choice',i)
    }
    await chooseTower(7)
    const pair=await read()
    assert.equal(pair.found,2)
    assert.ok(pair.score>0.99999 && !pair.solved)
    await picture('offline-pair')
    await tap('return-ears:1')
    await watch('stereo',true)
    await watch('ready',true)
    const one=await read()
    assert.equal(one.found,1)
    assert.equal(one.cell,428)
    assert.ok(one.score>0.99999 && one.solved)
    await tap('return-room:2')
    await watch('room',2)
    await tap('return-port:2')
    await watch('port',3)
    for(let j=1;j<=5;j++) {
      await tap('return-less')
      await watch('shift',-j)
    }
    await watch('ready',true)
    await chooseTower(11)
    await watch('solved',true)
    const far=await read()
    assert.equal(far.high,1095)
    assert.equal(far.cell,620)
    await tap('return-save')
    await watch('saved',true)
    await picture('offline-echo-location')
    await tap('return-duet')
    const waitCall=(round,anchor,landed)=>page.waitForFunction(([r,a,w])=>{
      const s=JSON.parse(window.infinity.game.peek())
      return s.ready && s.duet?.round===r && s.duet?.anchor===a && s.duet?.landed===w
    }, [round,anchor,landed])
    const peak=s=>s.duet.bars.indexOf(Math.max(...s.duet.bars.filter(Number.isFinite)))
    await waitCall(1,-1,false)
    const mixed=await read()
    assert.equal(mixed.duet.bars.length,35)
    assert.equal(mixed.found,0)
    const anchor=peak(mixed)
    await chooseTower(anchor)
    await picture('offline-two-towers')
    await tap('duet-cut')
    await waitCall(1,anchor,false)
    const separated=await read()
    assert.equal(separated.duet.bars[anchor],null)
    assert.equal(separated.found,1)
    assert.ok(separated.duet.energy>0 && separated.duet.energy<1)
    const faint=peak(separated)
    await chooseTower(faint)
    await watch('solved',true)
    await tap('return-end')
    await watch('cursor',144)
    await picture('offline-cancel')
    await tap('duet-reset')
    await waitCall(1,-1,false)
    assert.deepEqual((await read()).duet.bars,mixed.duet.bars)
    await chooseTower(anchor)
    await tap('duet-cut')
    await waitCall(1,anchor,false)
    assert.deepEqual((await read()).duet.bars,separated.duet.bars)
    await chooseTower(faint)
    await watch('solved',true)
    await tap('duet-confirm')
    await waitCall(1,anchor,true)
    const rescued=await read()
    assert.equal(rescued.duet.before,mixed.duet.bars[faint])
    assert.equal(rescued.duet.cuts,2)
    assert.ok(Math.abs(rescued.duet.ratio-.25)<.0005)
    await picture('offline-double-rescue')
    await tap('duet-next')
    await waitCall(2,-1,false)
    const again=await read()
    assert.notDeepEqual(again.duet.bars,mixed.duet.bars)
    await tap('duet-exit')
    await watch('duet',null)
    await watch('saved',true)
    await watch('ready',true)
    result.undertow={pair,one,far,mixed,separated,rescued,again}
    await tap('return-back')
    await enter('ripple')
    await tap('wave-back')
    await enter('braid')
    await watch('loaded',true)
    await tap('seam-go')
    await enter('chamber')
    assert.equal((await read()).level,'合唱时钟')
    result.route=route
  }
  {
    await page.goto('about:blank')
    const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(home?.fromServiceWorker(),true)
    await enter('home')
    await tap('braid')
    await enter('braid')
    await tap('phase-sea')
    await enter('ripple')
    await tap('draw-reef')
    await enter('reef')
    await watch('solving',false)
    const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('reef-map')])
    for(const [i,row] of [6,9,12,15].entries()){
      await page.touchscreen.tap(x+w*23/48,y+h*row/32)
      await watch('rocks',i+1)
      await watch('painting',false)
    }
    await watch('solving',false)
    const drawn=await read()
    assert.deepEqual(drawn.sites,[862,926])
    await picture('offline-reef')
    await tap('reef-send')
    const sent=page.waitForEvent('download')
    await tap('reef-file')
    const file=await sent
    assert.equal(file.suggestedFilename(),'wave-map.infinity')
    const paper=await readFile(await file.path())
    assert.equal(paper.length,32)
    assert.ok(paper.includes(Buffer.from('REEF')))
    await writeFile(join(out,'wave-map.infinity'),paper)
    const receipt=new URL(url)
    receipt.hash='w='+paper.toString('base64url')
    await page.goto('about:blank')
    const opened=await page.goto(receipt.href,{waitUntil:'domcontentloaded'})
    assert.equal(opened?.fromServiceWorker(),true)
    await enter('reef')
    await watch('guest',true)
    const guest=await read()
    assert.equal(guest.phase,0)
    assert.equal(guest.correct,false)
    const [px,py,pw,ph]=await page.evaluate(()=>[...window.infinity.game.spot('reef-phase')])
    await page.touchscreen.tap(px+pw*15/23,py+ph/2)
    await watch('phase',15)
    const solution=await read()
    assert.equal(solution.correct,true)
    await picture('offline-reef-solution')
    result.reef={drawn,guest,solution,code:paper.toString('base64url')}
  }
  {
    await page.goto('about:blank')
    const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(home?.fromServiceWorker(),true)
    await enter('home')
    await tap('braid')
    await enter('braid')
    await tap('sling')
    await enter('sling')
    await tap('shot-room:2')
    await watch('room',2)
    const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('shot-map')])
    await page.touchscreen.tap(x+w*21.5/41,y+h*6.5/41)
    await watch('mask',3)
    const edge=await read()
    assert.deepEqual(edge.aim,[21,34])
    assert.deepEqual(edge.ends,[11,1])
    assert.equal(edge.solved,false)
    // Half a cell of scatter can all be white even when a full-cell
    // nudge misses. Finish the measurement offline before taking a shot.
    const [bx,by,bw,bh]=await page.evaluate(()=>[...window.infinity.game.spot('shot-fire')])
    const hold=pad
    await unreachable('before-rain')
    await hold.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:bx+bw/2,y:by+bh/2,id:1}]})
    try {
      const t=await page.evaluate(()=>JSON.parse(window.infinity.game.stats()).time)
      await page.waitForFunction(t=>JSON.parse(window.infinity.game.stats()).time>t+0.54,t)
    } finally {
      await hold.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    }
    await watch('rain',true)
    await watch('flying',false)
    const rain=await read()
    assert.equal(rain.done,0)
    assert.equal(rain.delivered,false)
    assert.equal(rain.marked,false)
    assert.equal(rain.ready,81)
    assert.deepEqual(rain.counts,[81,81,81])
    assert.equal(rain.solved,false)
    await unreachable('after-rain')
    await picture('offline-rain')
    await tap('shot-nudge:3')
    await watch('solved',true)
    await tap('shot-fire')
    await watch('delivered',true)
    await watch('done',1)
    const shot=await read()
    assert.deepEqual(shot.aim,[21,35])
    assert.deepEqual(shot.neighbours,[true,true,true,true])
    assert.equal(shot.marked,true)
    await picture('offline-shot')
    const reload=await page.reload({waitUntil:'domcontentloaded'})
    assert.equal(reload?.fromServiceWorker(),true)
    await enter('home')
    await tap('braid')
    await enter('braid')
    await tap('sling')
    await enter('sling')
    await watch('done',1)
    await tap('shot-room:2')
    await watch('marked',true)
    const saved=await read()
    assert.deepEqual(saved.aim,shot.aim)
    assert.deepEqual(saved.ends,shot.ends)
    assert.equal(saved.rain,false)
    result.shot={edge,rain,shot,saved}
  }
  {
    // A ray through the very same paused universe on both sides of
    // the critical cone. All touch coordinates are in CSS pixels.
    await page.goto('about:blank')
    const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(home?.fromServiceWorker(),true)
    await enter('home')
    await tap('table')
    await enter('sandbox')
    const choosing=await page.evaluate(()=>!!window.infinity.game.spot('scene:4'))
    if(!choosing){
      await tap('menu')
      await tap('tab:0')
    }
    await tap('scene:4')
    await page.waitForFunction(()=>{
      const p=JSON.parse(window.infinity.game.peek())
      return p.scene==='feast' && p.tick>5 && !window.infinity.game.spot('scene:4')
    })
    await tap('lever')
    await watch('lever',0)
    const before=await read()
    assert.equal(before.needle,null)
    const probe=pad
    await probe.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:180,y:360,id:1}]})
    const ray=async (state)=>{
      await page.waitForFunction(to=>JSON.parse(window.infinity.game.peek()).needle?.state===to,state)
      return (await read()).needle
    }
    const radial=await ray('horizon')
    assert.equal(radial.inverse,1)
    assert.ok(radial.angle<1e-6)
    const r=radial.observer
    const shadow=Math.asin(1.5*Math.sqrt(3*(1-1/r))/r)
    assert.ok(Math.abs(shadow-radial.shadow)<1e-10)
    const d=Math.ceil(Math.tan(shadow)*360/.62*1.07)+1
    assert.ok(d>=8 && d<120)
    await probe.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:180+d,y:360,id:1}]})
    const escape=await ray('infinity')
    assert.equal(escape.inverse,0)
    assert.ok(Math.abs(escape.angle-Math.atan(d*.62/360))<1e-6)
    assert.ok(escape.phi>Math.PI && escape.points>40)
    await picture('offline-ray')
    await probe.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]})
    await unreachable('ray')
    await watch('needle',null)
    const after=await read()
    for(const key of ['hash','lg','lines','tick','pick','lever']) assert.equal(after[key],before[key])
    result.photon={radial,escape,tick:after.tick,hash:after.hash,afterCancel:after.needle}
  }
  {
    const again=async(restored=false)=>{
      const ready=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(ready?.fromServiceWorker(),true)
      await enter('home')
      await tap('table')
      await enter('sandbox')
      if(!restored) {
        const mode=await page.waitForFunction(()=>window.infinity.game.spot('scene:4')?'choose':window.infinity.game.spot('photon-clock')?'clock':null)
        if((await mode.jsonValue())==='choose') await tap('scene:4')
      }
      await watch('scene','feast')
      await tap('photon-clock')
      await enter('bezel')
    }
    await again()
    const initial=await read()
    assert.equal(initial.solar,400)
    assert.equal(initial.book,0)
    assert.ok(Math.abs(initial.seconds-8*Math.PI**2*400*31557600/(63241.077*.01)**3)<1e-6)
    const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('echo-dial:0')])
    await page.touchscreen.tap(x+w*98/319,y+h/2)
    await page.waitForFunction(()=>Math.abs(JSON.parse(window.infinity.game.peek()).dial[0]-99)<=2)
    for(let i=0;i<2;i++){
      const v=(await read()).dial[0]
      if(v===99) break
      await tap(v<99?'echo-inc:0':'echo-dec:0')
      await page.waitForFunction(old=>JSON.parse(window.infinity.game.peek()).dial[0]!==old,v)
    }
    await watch('solved',true)
    await tap('echo-fire')
    await watch('book',1)
    const stamp=await read()
    assert.equal(stamp.judged,true)
    assert.deepEqual(stamp.dial,[99,1,0])
    await picture('offline-clock')
    await page.goto('about:blank')
    await again(true)
    await watch('stage',1)
    await tap('echo-room:0')
    await watch('stage',0)
    const recovered=await read()
    assert.deepEqual(recovered.dial,stamp.dial)
    assert.deepEqual(recovered.arrivals,stamp.arrivals)
    assert.equal(recovered.solved,true)
    assert.equal(recovered.book,1)
    await tap('echo-room:2')
    await watch('stage',2)
    const pair=await read()
    const [left,top,width,height]=await page.evaluate(()=>[...window.infinity.game.spot('echo-probe')])
    const cx=left+width/2,cy=top+height/2
    await pad.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:cx,y:cy,id:1}]})
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).probe?.rate===null)
    const inside=(await read()).probe
    assert.ok(inside.r<1)
    assert.deepEqual(inside.passages,[null,null])
    await pad.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:cx+.36*width,y:cy,id:1}]})
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).probe?.r>3)
    const detector=(await read()).probe
    assert.ok(Math.abs(detector.r-3.6)<.12)
    assert.ok(Math.abs(detector.rate-Math.sqrt((1-1/detector.r)/.8))<1e-9)
    assert.equal(detector.passages.length,2)
    for (const [j,[[p,t],[q,v]]] of detector.passages.entries()){
      const lag=j===1?pair.dial[2]/4:0
      const phi=pair.arrivals[j]/Math.sqrt(200)
      assert.ok(p>0 && q>p && t>0 && v>t)
      assert.ok(Math.abs(t+v-detector.rate*(lag+pair.arrivals[j]))<1e-9)
      assert.ok(Math.abs(p+q-pair.errors[j]-(j===0?4*Math.PI+phi:2*Math.PI-phi))<1e-9)
    }
    await picture('offline-ring')
    await pad.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    await watch('probe',null)
    assert.deepEqual(await read(),pair)
    result.clock={initial,stamp,recovered,pair,inside,detector}
  }
  await unreachable('clock')
  {
    // Load the six records produced by the preceding games, still offline.
    const fromHome=async()=>{
      await page.goto('about:blank')
      const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(home?.fromServiceWorker(),true)
      await enter('home')
      await tap('braid')
      await enter('braid')
      await tap('seventh')
      await enter('meridian')
      await watch('ready',true)
    }
    await fromHome()
    const board=await read()
    assert.equal(board.sites,6)
    assert.equal(board.possible,1)
    assert.equal(board.saved,-1)
    assert.ok(board.eyes.every((e,i)=>e>4*i && e<=4*i+4))
    const [x,y,w,h]=await page.evaluate(()=>[...window.infinity.game.spot('star-focus')])
    await page.touchscreen.tap(x+w*48/84,y+h/2)
    await watch('focus',48)
    await watch('lights',7)
    await tap('star-print')
    await watch('confirmed',true)
    const seen=await read()
    assert.equal(seen.au,16)
    assert.equal(seen.saved,48)
    await picture('offline-parallax')
    await tap('star-dither')
    const plate=async (key,value)=>{
      await page.waitForFunction(([k,v])=>JSON.parse(window.infinity.game.peek()).develop?.[k]===v,[key,value])
      return (await read()).develop
    }
    await plate('taps',0)
    for(const k of [0,1,2,3])await tap('plate-shift:'+k)
    const coarse=await plate('taps',15)
    assert.equal(coarse.clear,false)
    assert.deepEqual(coarse.span,[2,8])
    await picture('offline-blur')
    await tap('plate-clear')
    await plate('taps',0)
    for(const k of [1,7,8,14])await tap('plate-shift:'+k)
    const sharp=await plate('taps',0x4182)
    assert.equal(sharp.clear,true)
    assert.deepEqual(sharp.span,[2,2])
    assert.ok(Math.abs(sharp.error-Math.SQRT2/8)<1e-12)
    await picture('offline-dither')
    await tap('plate-develop')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).develop?.choices.length===7)
    const sample=(await read()).develop
    const indices=sample.lights.flatMap((row,i)=>row.every(v=>v===1)?[i]:[])
    assert.equal(indices.length,1)
    const index=indices[0]
    assert.equal(sample.choices[index],54)
    await tap('plate-depth:'+index)
    await plate('chosen',54)
    await tap('plate-save')
    const both=await plate('saved',true)
    await watch('second',54)
    await picture('offline-both')
    await fromHome()
    const restored=await read()
    assert.equal(restored.confirmed,true)
    assert.equal(restored.lights,7)
    assert.equal(restored.focus,seen.focus)
    assert.equal(restored.second,54)
    assert.deepEqual(restored.eyes,seen.eyes)
    await tap('star-dither')
    const opened=await plate('saved',true)
    assert.deepEqual(opened,both)
    await picture('offline-recovered-star')
    result.meridian={board,seen,coarse,sharp,sample,both,restored,opened}
  }
  await unreachable('parallax')
  {
    // Let the observer try the wrong axis, then choose a different star.
    // All motion is delivered as regular touch input while still offline.
    const fromHome=async()=>{
      await page.goto('about:blank')
      const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(home?.fromServiceWorker(),true)
      await enter('home')
      await tap('braid')
      await enter('braid')
      await tap('dark-star')
      await enter('dark-star')
    }
    const act=async (key,field,value)=>{
      await tap('dark-'+key)
      await watch(field,value)
      return read()
    }
    await fromHome()
    const chart=await read()
    assert.equal(chart.miss,42)
    await picture('offline-dark-chart')
    await act('stage:2','stage',2)
    for(let i=1;i<=2;i++)await act('step:0','x',-i)
    for(let i=1;i<=4;i++)await act('step:3','z',i)
    const flat=await read()
    assert.deepEqual([flat.passive,flat.stars,flat.state],[0,0,'Ambiguous'])
    const perpendicular=await act('push:0','instrument',2)
    const weak=await act('push:1','instrument',5)
    assert.equal(perpendicular.mirrorPixels,0)
    assert.deepEqual([weak.mirrorPixels,weak.state,weak.stars],[1,'Ambiguous',0])
    await picture('offline-dark-weak')
    await act('aim:2','aim',2)
    const split=await act('push:1','instrument',7)
    assert.deepEqual(split.signal,[5,2,1,990,947,990])
    await act('read','inspect',true)
    await picture('offline-dark-split')
    const locked=await act('flip','state','Resolved')
    assert.deepEqual(locked.signal,[5,2,1,990,990,947])
    await tap('dark-enter')
    await enter('sandbox')
    const cosmos=await read()
    assert.deepEqual([cosmos.dim,cosmos.tick,cosmos.bodies,cosmos.lines,cosmos.lever],[4,61,4,2,0])
    assert.equal(cosmos.lineGap,19)
    assert.equal(cosmos.tracks,true)
    assert.equal(cosmos.twinPath,true)
    await picture('offline-dark-lines')
    await fromHome()
    const restored=await read()
    assert.deepEqual(restored,{...locked,inspect:false})
    await picture('offline-dark-restored')
    result.darkStar={chart,flat,perpendicular,weak,split,locked,cosmos,restored}
  }
  await unreachable('dark-star')
  {
    const visit = async () => {
      await page.goto('about:blank')
      const app = await page.goto(url.href, {waitUntil:'domcontentloaded'})
      assert.equal(app?.fromServiceWorker(),true)
      await enter('home')
      await tap('armillary')
      await enter('armillary')
      await tap('orbit-mode:1')
      await watch('loop',true)
    }
    await visit()
    await tap('loop-stage:2')
    await watch('test',2)
    const stops = [1,2,0,12,14,0]
    for(const [j,k] of stops.entries()){
      await tap('port:'+k)
      await watch('count',j+1)
    }
    const a=await read()
    assert.deepEqual([a.steps,a.raw,a.met,a.marks],[stops,[-521,521,-400,-600],true,1])
    await picture('offline-ring-forward')
    await tap('orbit-swap')
    await watch('met',false)
    const b=await read()
    assert.deepEqual([b.steps,b.raw,b.marks],[[12,14,0,1,2,0],[-521,521,-600,-400],1])
    assert.equal(a.angle,b.angle)
    assert.equal(b.error,15.76872569)
    await picture('offline-ring-reverse')
    await visit()
    const restored=await read()
    assert.deepEqual(restored,b)
    await tap('orbit-undo')
    await watch('count',5)
    await tap('orbit-recall')
    await watch('met',true)
    const recalled=await read()
    assert.deepEqual(recalled,a)
    await picture('offline-ring-recalled')
    result.armillary={a,b,restored,recalled}
  }
  await unreachable('armillary')
  {
    const sail=async steps=>{
      for (const [i,k] of steps.entries()) {
        await tap('port:'+k)
        await watch('count',i+1)
      }
    }
    const bench=async()=>{
      await tap('orbit-mode:2')
      await watch('light',true)
      await tap('beam-stage:4')
      await watch('test',4)
    }
    await bench()
    await sail([1,2,4,16,21,0])
    const closed=await read()
    assert.deepEqual(closed.spin,[18,-36,0,-36])
    await tap('beam-keep')
    await watch('count',0)
    await sail([1,15,6,8,10,0])
    const recombined=await read()
    assert.deepEqual(recombined.raw,closed.raw)
    assert.deepEqual(recombined.arm,closed.steps)
    assert.deepEqual(recombined.spin,[-18,36,0,36])
    assert.deepEqual(recombined.power,[0,1])
    await picture('offline-spin-twin')
    await tap('phase-light')
    await watch('phase',1)
    const quarter=await read()
    assert.ok(Math.abs(quarter.power[0]-.5)<1e-12)
    await picture('offline-spin-quarter')
    await tap('phase-light')
    await watch('phase',2)
    const inverted=await read()
    assert.deepEqual(inverted.power,[1,0])
    await picture('offline-spin-inverted')
    await tap('beam-swap')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).arm?.[1]===15)
    const exchanged=await read()
    assert.deepEqual(exchanged.power,inverted.power)
    assert.deepEqual(exchanged.reference,inverted.spin)
    assert.deepEqual(exchanged.spin,inverted.reference)
    await tap('beam-swap')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).arm?.[1]===2)
    assert.deepEqual(await read(),inverted)
    await tap('beam-clear')
    await watch('phase',2)
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).arm?.length===0)
    const cleared=await read()
    assert.ok(Math.abs(cleared.power[0]-2/3)<1e-12)
    await tap('beam-keep')
    await watch('count',0)
    const app=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(app?.fromServiceWorker(),true)
    await enter('home')
    await tap('armillary')
    await enter('armillary')
    await bench()
    const swapped=await read()
    assert.deepEqual(swapped.reference,recombined.spin)
    assert.deepEqual(swapped.arm,recombined.steps)
    assert.deepEqual(swapped.phase,0)
    await sail(closed.steps)
    const restored=await read()
    assert.deepEqual(restored.power,[0,1])
    assert.deepEqual(restored.spin,closed.spin)
    assert.deepEqual(restored.raw,closed.raw)
    await picture('offline-spin-reversed')
    result.spin={closed,recombined,quarter,inverted,exchanged,cleared,swapped,restored}
  }
  await unreachable('spin')
  {
    const send=async name=>{
      await tap('post-send')
      await watch('outbox',true)
      const pending=page.waitForEvent('download')
      await tap('post-file')
      const file=await pending
      assert.equal(file.suggestedFilename(),name)
      const bytes=await readFile(await file.path())
      assert.ok(bytes.length<=32 && bytes.includes(Buffer.from('MISS')))
      await writeFile(join(out,name),bytes)
      return bytes.toString('base64url')
    }
    const open=async (code)=>{
      const link=new URL(url)
      if(code) link.hash='w='+code
      await page.goto('about:blank')
      const app=await page.goto(link.href,{waitUntil:'domcontentloaded'})
      assert.equal(app?.fromServiceWorker(),true)
      if(!code){
        await enter('home')
        await tap('armillary')
      }
      await enter('armillary')
      if(!code) await tap('orbit-mode:3')
      await watch('mail',true)
      return read()
    }
    const sail=async path=>{
      for(const [i,k] of path.entries()){
        await tap('port:'+k)
        await watch('count',i+1)
      }
      return read()
    }
    await tap('orbit-mode:3')
    await watch('mail',true)
    await tap('post-example')
    await watch('select',true)
    const cut=await read()
    assert.deepEqual([cut.guest,cut.lost,cut.source,cut.spin],[false,3,[1,3,4,16,21,0],[0,-24,-6,-48]])
    await picture('offline-detour-cut')
    const note=await send('detour.infinity')
    const opened=await open(note)
    assert.deepEqual([opened.guest,opened.test,opened.received,opened.source,opened.steps],[true,true,false,cut.source,[]])
    const dark=await sail([1,22,8,9,21,0])
    assert.deepEqual([dark.raw,dark.power,dark.solved,dark.kept],[cut.raw,[0,1],false,false])
    await picture('offline-detour-dark')
    await tap('orbit-retry')
    await watch('hint',true)
    const guide=await read()
    assert.deepEqual([guide.routes,guide.next,guide.count],[1,1<<21,0])
    const repaired=await sail([21,9,8,22,1,0])
    assert.deepEqual([repaired.raw,repaired.power,repaired.solved,repaired.spin],[cut.raw,[1,0],true,cut.spin])
    await picture('offline-detour-light')
    const reply=await send('detour-reply.infinity')
    assert.notEqual(reply,note)
    const visited=await open(reply)
    assert.deepEqual([visited.guest,visited.received,visited.steps,visited.solved],[true,true,repaired.steps,true])
    await tap('orbit-reset')
    await watch('count',0)
    await tap('post-original')
    await watch('solved',true)
    assert.deepEqual(await read(),visited)
    await picture('offline-detour-reply')
    const restored=await open()
    assert.deepEqual(restored,cut)
    result.detour={note,reply,cut,opened,dark,guide,repaired,visited,restored}
  }
  await unreachable('detour')
  {
    const open=async()=>{
      await page.goto('about:blank')
      const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(home?.fromServiceWorker(),true)
      await enter('home')
      await tap('braid')
      await enter('braid')
      await tap('narrows')
      await enter('narrows')
      return read()
    }
    const base=await open()
    assert.deepEqual(base.gates,[false,false,false])
    await tap('burn-trip:2')
    await watch('mission',2)
    const wrong=await read()
    assert.equal(wrong.end,'Moon')
    await tap('burn-pin')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).pinned?.[1]===10)
    await tap('burn-angle:0')
    await watch('angle',5)
    const launch=await read()
    assert.deepEqual([launch.end,launch.parallel,launch.stamps],['Sun',true,0])
    assert.ok(Math.abs(launch.level-wrong.level)<1e-13)
    assert.ok(Math.abs(launch.target-2.17882)<5e-6)
    await picture('offline-narrows-pair')
    for(const i of [0,1,4]){
      await tap('burn-event')
      await watch('t',launch.times[i])
    }
    const closed=await read()
    assert.deepEqual([closed.solved,closed.stamps,closed.best],[true,1,[86,5]])
    assert.ok(closed.rotating[2]<0 && Math.abs(closed.rotating[0]-.4380759585384446)<1e-9)
    await tap('burn-axes')
    await watch('frame',true)
    const inertial=await read()
    assert.deepEqual(inertial,{...closed,frame:true})
    await picture('offline-narrows-turn')
    await tap('burn-world')
    await enter('sandbox')
    const cosmos=await read()
    assert.deepEqual([cosmos.dim,cosmos.tick,cosmos.bodies,cosmos.lines,cosmos.twin,cosmos.lever],[3,1,3,2,1,0])
    await picture('offline-narrows-branches')
    const restored=await open()
    assert.deepEqual(restored,inertial)
    await picture('offline-narrows-restored')
    result.narrows={base,wrong,launch,closed,inertial,cosmos,restored}
  }
  await unreachable('narrows')

  {
    const open=async()=>{
      await page.goto('about:blank')
      const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(home?.fromServiceWorker(),true)
      await enter('home')
      await tap('rooms')
      await enter('atlas')
      await tap('returning')
      await enter('returning')
      return read()
    }
    const base=await open()
    assert.deepEqual([base.task,base.setting,base.seals],[0,[10,40],0])
    await tap('rift-task:6')
    await watch('task',6)
    // A tap updates the desk after drawing. Its two old paths still have
    // hit boxes until the first layout containing all three free paths.
    await page.waitForFunction(()=>!!window.infinity.game.spot('rift-path:2'))
    await tap('rift-path:1')
    await watch('rank',1)
    const offset=await read()
    assert.equal(offset.angles.length,3)
    assert.ok(Math.abs(offset.angles[1]+48.652626)<1e-6)
    const event=async i=>{
      await tap('rift-next')
      await watch('t',offset.times[i])
      return read()
    }
    const born=await event(0)
    const meeting=await event(1)
    const [[x,z],[u,w]]=meeting.points
    assert.ok(Math.abs(Math.hypot(x-u,z-w)-1.5)<1e-10)
    await picture('offline-rift-contact')
    const early=await event(3)
    assert.ok(early.t<early.times[2] && Math.abs(Math.hypot(...early.points[1])-15)<1e-10)
    await picture('offline-rift-first')
    await tap('rift-path:2')
    await watch('rank',2)
    const other=await read()
    assert.equal(other.t,early.t)
    assert.deepEqual(other.alive,[false,false])
    await picture('offline-rift-other')
    const restored=await open()
    assert.deepEqual(restored,other)
    await tap('rift-path:1')
    await watch('rank',1)
    assert.deepEqual(await read(),early)
    const closed=await event(2)
    assert.deepEqual(closed.alive,[true,false])
    assert.ok(Math.abs(closed.t-born.t-17.5)<1e-10)
    assert.ok(Math.abs(born.points[1][1]+closed.points[0][1]-6.75)<1e-10)
    await picture('offline-rift-entry')
    result.returning={base,offset,born,meeting,early,other,restored,closed}
  }
  await unreachable('returning')

  {
    const open=async()=>{
      await page.goto('about:blank')
      const home=await page.goto(url.href,{waitUntil:'domcontentloaded'})
      assert.equal(home?.fromServiceWorker(),true)
      await enter('home')
      await tap('braid')
      await enter('braid')
      await tap('caustic')
      await enter('caustic')
      return read()
    }
    const base=await open()
    assert.deepEqual([base.task,base.source,base.images.length,base.album,base.guest],
      [0,[1,15,12],3,0,[86,1]])
    await tap('lens-task:4')
    await watch('task',4)
    await tap('lens-x:0')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).source[1]===5)
    await tap('lens-y:1')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).source[2]===8)
    const sky=await read()
    const times=result.narrows.restored.times
    assert.deepEqual(sky.pulses,[[0,times[0]],[1,times[1]],[4,times[4]]])
    assert.deepEqual([sky.images.length,sky.events.length,sky.edges,sky.t],[5,15,384,0])
    await picture('offline-lens-sky')
    await tap('lens-table')
    await tap('lens-echo:7')
    await watch('ready',true)
    const boat=await read()
    assert.deepEqual(boat.lit,[[0,3],[2,0],[1,1]])
    assert.equal(boat.t,boat.events[6][2])
    assert.ok(Math.abs(boat.t-2.1836778629292146)<1e-10)
    for(const [i,j,t] of boat.events)assert.equal(t,boat.pulses[i][1]+4*boat.images[j][3])
    await tap('lens-shoot')
    await watch('album',1)
    const photo=await read()
    assert.deepEqual(photo,{...boat,album:1,record:[1,5,8]})
    await picture('offline-lens-shutter')
    await tap('lens-task:5')
    await watch('task',5)
    await tap('lens-guest')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).burn[0]===86)
    const connected=await read()
    assert.deepEqual(connected.pulses,boat.pulses)
    assert.notDeepEqual(connected.events,boat.events)
    await tap('lens-table')
    await tap('lens-echo:7')
    await watch('focus',1)
    const flight=await read()
    assert.equal(flight.t,connected.events[4][2])
    await picture('offline-lens-guest')
    const restored=await open()
    assert.deepEqual(restored,{...flight,table:false})
    await tap('lens-task:4')
    await watch('task',4)
    await tap('lens-recall')
    await watch('ready',true)
    const recalled=await read()
    assert.deepEqual(recalled,{...photo,table:false})
    await picture('offline-lens-album')
    result.caustic={base,sky,boat,photo,connected,flight,restored,recalled}
  }
  await unreachable('caustic')
  // A fresh offline player can start from the Wiki, lose the instrument
  // for a generation, then take both plates and focus on a real neighbour.
  {
    await page.goto('about:blank')
    const response=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(response?.fromServiceWorker(),true)
    await enter('home')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.stats()).time>=3.5)
    await tap('wiki')
    const book=page.frameLocator('dialog.handbook iframe')
    await book.locator('#q').fill('双片码')
    const article=book.locator('#parallax')
    assert.equal(await article.locator('.answer[open]').count(),0)
    await article.locator('a[href^="./#w="]').tap()
    await enter('explore')
    const record=async (step,ready)=>{
      const measured=await page.waitForFunction(([phase,r])=>{
        const frame=JSON.parse(window.infinity.game.peek())
        const s=frame.glass
        // The almanac can arrive before the terrain and the town's central plot.
        return s?.phase===phase && s.stopped && (r===null || s.ready===r) &&
               !JSON.parse(window.infinity.game.stats()).transitioning ? frame : null
      },[step,ready??null])
      const s=await measured.jsonValue()
      await measured.dispose()
      assert.ok(s.feet && s.solid && s.glass.stopped && !s.glass.replayed)
      assert.deepEqual([s.glass.city,s.glass.target],['奇恒','霁舟'])
      return s
    }
    const gap=await record('gap')
    assert.equal(gap.glass.landmark,'石碑')
    await tap('glass-begin')
    const first=await record('first',true)
    assert.equal(first.glass.landmark,'星仪')
    assert.ok(first.years<gap.years && first.glass.alt>=8)
    await picture('offline-star-plate')
    await tap('glass-shoot')
    const hidden=await record('second',false)
    assert.ok(hidden.years>gap.years && hidden.glass.alt<8)
    const choose=async(name,t,inset=0)=>{
      const [x,y,w,h]=await page.evaluate(k=>Array.from(window.infinity.game.spot(k)),name)
      const point=x+inset+t*(w-2*inset)
      assert.ok(point>0 && point<360 && y>0 && y+h<720)
      await page.touchscreen.tap(point,y+h/2)
    }
    await choose('glass-nights',6.5/12)
    const second=await record('second',true)
    assert.deepEqual(second.glass.nights,[0,6])
    assert.ok(second.glass.alt>=8)
    await tap('glass-shoot')
    const focus=await record('focus',false)
    assert.equal(focus.glass.dial,60)
    assert.ok(Math.abs(focus.glass.angle-7.221817)<1e-6)
    await choose('glass-dial',30/115,6)
    await record('focus',true)
    await tap('glass-shoot')
    const fixed=await record('fixed',true)
    assert.equal(fixed.glass.dial,35)
    assert.deepEqual(fixed.glass.nights,[0,6])
    await picture('offline-star-fix')
    result.parallax={gap,first,hidden,second,focus,fixed}
    await unreachable('star-plates')
    await tap('glass-library')
    const receipt=async(phase,turns,sent,cursor=1148)=>{
      const handle=await page.waitForFunction(([mode,turn,k,year])=>{
        const s=JSON.parse(window.infinity.game.peek())
        const l=s.library
        return l?.ready && l.phase===mode && l.turns[0]===turn && l.sent===k &&
          l.cursor===year && !JSON.parse(window.infinity.game.stats()).transitioning ? s : null
      },[phase,turns,sent,cursor])
      const s=await handle.jsonValue()
      await handle.dispose()
      const b=s.library
      assert.ok(s.feet && s.solid && s.years>=cursor*10 && s.years<(cursor+1)*10)
      assert.deepEqual([b.site,b.max,b.turns[1],b.replay,b.goal,b.plain],[0,8,0,false,16,33])
      assert.equal(b.landmark,sent && turns===6 ? '星仪':'石碑')
      assert.equal(b.actual,sent && turns===6?49:33)
      return s
    }
    const plan=await receipt('plan',1,false)
    await choose('shelf-line',4/7,6)
    const early=await receipt('plan',5,false)
    await tap('shelf-send')
    const miss=await receipt('inspect',5,true)
    assert.equal(miss.years,early.years)
    assert.ok(!miss.library.won && miss.library.score===33)
    await picture('offline-library-early')
    await tap('shelf-again')
    const revised=await receipt('plan',5,false)
    assert.equal(revised.years,early.years)
    assert.deepEqual(revised.library,early.library)
    await tap('shelf-more')
    const six=await receipt('plan',6,false)
    assert.ok(Math.abs(six.library.arrivals[0]-11482.732442715)<1e-6)
    await tap('shelf-send')
    const restored=await receipt('inspect',6,true)
    assert.equal(restored.years,early.years)
    assert.ok(restored.library.won && restored.library.score===49)
    await picture('offline-library-built')
    await tap('shelf-original')
    const stone=await receipt('inspect',6,false)
    assert.equal(stone.years,restored.years)
    await picture('offline-library-stone')
    await tap('shelf-original')
    const sent=await receipt('inspect',6,true)
    assert.equal(sent.years,restored.years)
    assert.deepEqual(sent.library,restored.library)
    await choose('shelf-log',5.5/6)
    const later=await receipt('inspect',6,true,1149)
    await choose('shelf-log',4.5/6)
    const there=await receipt('inspect',6,true)
    assert.equal(there.years,sent.years)
    assert.deepEqual(there.library,sent.library)
    result.library={plan,early,miss,revised,six,restored,stone,sent,later,there}
  }
  await unreachable('library')
  // The four times in the guest file's world admit two causal fixes.
  // Only the selected spare receiver can tell which town to visit.
  {
    await page.goto('about:blank')
    const response=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(response?.fromServiceWorker(),true)
    await enter('home')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.stats()).time>=3.5)
    await tap('wiki')
    const book=page.frameLocator('dialog.handbook iframe')
    await book.locator('#q').fill('求救码')
    assert.equal(await book.locator('#fix .answer[open]').count(),0)
    const published=await book.locator('#duet a[href^="./#w="]').evaluateAll(list=>list.map(a=>a.getAttribute('href')))
    assert.equal(published.length,2)
    const link=book.locator('#fix a[href^="./#w="]')
    assert.equal(await link.getAttribute('href'),'./#w=4oieVwEsxK1fCgoBQ0FMTAQBAAAB')
    await link.tap()
    await enter('fix')
    const read=()=>page.evaluate(()=>JSON.parse(window.infinity.game.peek()))
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).ready && !JSON.parse(window.infinity.game.stats()).transitioning)
    const letter=await read()
    assert.ok(letter.guest && letter.site===0 && !letter.marked)
    assert.deepEqual(letter.cities,['奇恒','希比港'])
    // Blow the real sketch through the same city we are trying to locate.
    // Return through a wrong seam, undo the error, then use only measured flux.
    {
      const ready=async key=>page.waitForFunction(k=>!!window.infinity.game.spot(k)
        && !JSON.parse(window.infinity.game.stats()).transitioning,key)
      await tap('call-mail')
      await ready('call-wind')
      await tap('call-wind')
      await enter('windpost')
      await ready('wind-send')
      const sheet=await read()
      assert.ok(sheet.city==='奇恒' && sheet.year===11470 && sheet.walls===272
        && sheet.ink===1026 && sheet.phase==='Draw')
      await tap('wind-send')
      await ready('wind-invert')
      const turn=await read()
      assert.ok(turn.time===120 && turn.town>0 && turn.matches<8)
      assert.deepEqual(turn.north,[136,108,106,112,114,111,98,123])
      await picture('offline-wind-street')
      await tap('wind-invert')
      await ready('wind-retry')
      const miss=await read()
      assert.ok(!miss.solved && miss.hit===75 && miss.time===0 && miss.trials===1)
      await picture('offline-wind-miss')
      await tap('wind-retry')
      await ready('wind-invert')
      const again=await read()
      assert.deepEqual(again,{...turn,trials:1})
      const good=again.south.findIndex((_,i,a)=>again.north.every((v,j)=>a[(i+j)%8]===v))
      assert.equal(good,7)
      await tap('wind-right')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).shift===7)
      const pair=await read()
      assert.deepEqual(pair.aligned,turn.north)
      assert.ok(pair.matches===8 && pair.state===turn.state)
      await unreachable('windpost')
      await tap('wind-invert')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).solved)
      const receipt=await read()
      assert.ok(receipt.hit===1026 && receipt.town===0 && receipt.time===0 && receipt.trials===2)
      await picture('offline-wind-home')
      // The second nib shares every drawn cell with the first one. Take
      // the actual lock reading, never pass the gate number to the engine.
      await tap('wind-add')
      await ready('wind-wipe')
      const blank=await read()
      assert.ok(blank.adding && blank.blue===0 && blank.ink===1026 && !blank.ready
        && blank.city==='希比港' && blank.state===sheet.state)
      await tap('wind-sign')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).blue===1026)
      const two=await read()
      assert.ok(two.ready && two.ink===2052 && two.dye!==sheet.dye)
      await tap('wind-post')
      await ready('ink-file')
      assert.deepEqual(await read(),{...two,cover:true})
      await picture('offline-ink-envelope')
      await tap('back')
      await ready('wind-send')
      await tap('wind-send')
      await ready('wind-invert')
      const shared=await read()
      assert.ok(shared.town>0 && shared.ink===2052 && shared.dye!==two.dye)
      const align=shared.south.findIndex((_,i,a)=>shared.north.every((v,j)=>a[(i+j)%8]===v))
      assert.equal(align,2)
      for(let i=0;i<align;i++){
        await tap('wind-left')
        await page.waitForFunction(step=>JSON.parse(window.infinity.game.peek()).shift===step,i+1)
      }
      await unreachable('airmail')
      await tap('wind-invert')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).solved)
      const together=await read()
      assert.ok(together.hit===2052 && together.dye===two.dye && together.state===two.state)
      const views=[]
      for(const [index,label] of ['gold','blue','both'].entries()){
        await tap('wind-head')
        const view=(index+1)%3
        await page.waitForFunction(v=>JSON.parse(window.infinity.game.peek()).view===v,view)
        views.push(await read())
        assert.deepEqual(views.at(-1),{...together,view})
        await picture('offline-ink-'+label)
      }
      result.airmail={blank,two,shared,together,views}
      // Only moves visible on the pad are sent. Check the continuous
      // position as well as both survey maps after every stop.
      await tap('wind-walk')
      await enter('inkwalk')
      await ready('walk-help')
      const trail=[await read()]
      const signature=[0,4,8,9,25,26,27,23,7,11,15]
      assert.deepEqual(trail[0].shafts,[9,7])
      assert.deepEqual(trail[0].cell,[0,0,0])
      assert.ok(trail[0].steps===0 && trail[0].shortest===10 && trail[0].hint===-1)
      await picture('offline-inkwalk-gold')
      await tap('walk-help')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).hint===0)
      await unreachable('inkwalk')
      let trace=1,crossed=0
      for(const [i,k] of signature.entries()){
        if(!i)continue
        const prev=trail[i-1],delta=k-signature[i-1]
        const action=Math.abs(delta)===16?4:[4,1,-4,-1].indexOf(delta)
        assert.equal(prev.allowed[action],true)
        await tap(['walk-n','walk-e','walk-s','walk-w','walk-cross'][action])
        await page.waitForFunction(i=>{
          const s=JSON.parse(window.infinity.game.peek())
          return s.steps===i && s.moving===-1
        },i)
        const cur=await read()
        const x=k&3,z=(k>>2)&3,w=k>>4
        trace=(trace|(1<<k))>>>0
        if(action===4)crossed++
        assert.deepEqual(cur.cell,[x,z,w])
        assert.ok(cur.crossed===crossed && cur.trace===trace && cur.hint===-1
          && cur.landed>prev.landed && cur.solved===(i===10) && !cur.blocked)
        const [a,b,c,d]=cur.pos
        assert.ok(Math.hypot(a-2.3*(x-1.5),b,c+2.3*z,d-2.3*w)<(cur.solved?1:0.09))
        assert.ok(Math.abs(Math.abs(cur.hiddenW)-(action===4?0:1))<0.0001)
        if(i===5)await picture('offline-inkwalk-blue')
        trail.push(cur)
      }
      await ready('walk-return')
      await picture('offline-inkwalk-end')
      await tap('walk-shadow')
      await enter('inkshadow')
      await ready('shadow-wait')
      await unreachable('inkshadow')
      const stamps=[await read()]
      const change=[0,4,8,9,9,25,26,27,31,31,31]
      assert.deepEqual(stamps[0].old,signature)
      assert.deepEqual(stamps[0].live,[0])
      assert.deepEqual(stamps[0].stars,[[4,9],[10,31]])
      await picture('offline-shadow-start')
      // Make it too late, then make a different move on the same beat.
      for(const beat of [1,2]){
        await tap('shadow-wait')
        await page.waitForFunction(n=>JSON.parse(window.infinity.game.peek()).beat===n,beat)
      }
      const missed=await read()
      assert.equal(missed.possible,false)
      assert.deepEqual(missed.live,[0,0,0])
      await tap('shadow-help')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).beat===1)
      const saved=await read()
      assert.ok(saved.possible)
      assert.deepEqual(saved.live,missed.live)
      await tap('shadow-undo')
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).beat===0)
      for(let i=1;i<change.length;i++){
        const next=change[i],wait=next===change[i-1]
        if(!wait)assert.equal((stamps[i-1].open>>>next)&1,1)
        await tap(wait?'shadow-wait':'shadow-t'+next)
        await page.waitForFunction(n=>JSON.parse(window.infinity.game.peek()).beat===n,i)
        const q=await read()
        assert.deepEqual(q.live,change.slice(0,i+1))
        assert.deepEqual(q.old,signature)
        assert.ok(q.here===next && q.shadow===signature[i] && q.possible && !q.denied)
        assert.equal(q.caught,i<4?0:i===10?2:1)
        assert.equal(q.solved,i===10)
        if(i===4||i===10){
          assert.equal(q.here^q.shadow,16)
          await picture(i===4?'offline-shadow-paired':'offline-shadow-finish')
        }
        stamps.push(q)
      }
      result.inkshadow={stamps,missed,saved}
      // A question must not leak the white route. Send both versions
      // without leaving the solved board, and match the published cards.
      const post=async include=>{
        await tap('shadow-post')
        await enter('shadowpost')
        await ready('duet-ask')
        assert.deepEqual(await read(),{canReply:true,include:false,requested:false})
        if(include){
          await tap('duet-reply')
          await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).include===true)
          await picture('offline-duet-post')
        }
        const pending=page.waitForEvent('download')
        await tap('duet-file')
        const file=await pending
        const name=include?'reply.infinity':'shadow.infinity'
        assert.equal(file.suggestedFilename(),name)
        const data=await readFile(await file.path())
        assert.ok(data.length<=640)
        await writeFile(join(out,name),data)
        await tap('back')
        await enter('inkshadow')
        await ready('shadow-wait')
        assert.deepEqual(await read(),stamps.at(-1))
        return data.toString('base64url')
      }
      const reply=await post(true)
      const question=await post(false)
      assert.notEqual(question,reply)
      assert.deepEqual([question,reply].map(s=>'./#w='+s),published)
      result.duet={question,reply}
      await tap('shadow-wait')
      await enter('inkwalk')
      await ready('walk-return')
      assert.deepEqual(await read(),trail.at(-1))
      await tap('walk-return')
      await enter('windpost')
      await ready('wind-walk')
      assert.deepEqual(await read(),together)
      result.inkwalk={trail}
      await tap('back')
      await enter('fix')
      await ready('call-wind')
      await tap('back')
      await ready('call-mark')
      const after=await read()
      assert.deepEqual(after,letter)
      result.windpost={sheet,turn,miss,again,pair,receipt,after}
    }
    const listen=async(f,mask)=>{
      const [x,y]=await page.evaluate(f=>{
        const [left,top,w,h]=window.infinity.game.spot('call-curve')
        const pad=window.infinity.game.spot('call-minus')[2]*10/48
        return [left+pad+f*(w-2*pad),top+h*0.5]
      },f)
      await page.touchscreen.tap(x,y)
      await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).aligned)
      await tap('call-mark')
      await page.waitForFunction(mask=>JSON.parse(window.infinity.game.peek()).marked===mask,mask)
      const lock=await read()
      assert.ok(Math.max(...lock.errors.map(Math.abs))<1e-7)
      return lock
    }
    const early=await listen(.235,1)
    assert.ok(Math.abs(early.time-4.15376)<1e-4)
    await picture('offline-fix-first')
    const blind=await listen(.587,3)
    assert.ok(Math.abs(blind.time-10.367)<1e-3)
    assert.deepEqual(blind.predictions,[817,817])
    await tap('call-pick:1')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).note.includes('换一座'))
    assert.equal((await read()).land,-1)
    await picture('offline-fix-blind')
    await tap('call-post:0')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).post===0)
    const split=await read()
    assert.deepEqual(split.predictions,[761,893])
    assert.equal(split.actual,893)
    await tap('call-pick:1')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).land===1)
    const town=await read()
    await picture('offline-fix-located')
    await tap('call-land')
    await enter('explore')
    await page.waitForFunction(()=>{
      const f=JSON.parse(window.infinity.game.peek())
      return f.solid && f.feet && !f.landing && f.folk?.local?.here &&
        !JSON.parse(window.infinity.game.stats()).transitioning
    })
    const visit=await read()
    assert.ok(visit.feet && Math.floor(visit.years)===11470 && visit.folk.year===11470)
    assert.deepEqual([visit.folk.local.i,visit.folk.local.homes,visit.folk.local.walkers],[16,130,70])
    await picture('offline-fix-port')
    await tap('back')
    await enter('fix')
    const returned=await read()
    assert.deepEqual([returned.land,returned.marked,returned.post],[1,3,0])
    result.fix={letter,early,blind,split,town,visit,returned}
    await unreachable('fix')

    // The return address stays live. Walk a single object through its gate by holding
    // the same on-screen control a player uses. The scale must catch the unbroken hold.
    await tap('call-bridge')
    await enter('chamber')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).freight?.mass===12)
    const street=await read()
    const a=street.freight
    assert.deepEqual([a.from,a.to,a.km,a.homes,a.limit],['奇恒','希比港',6169,[19,130],18])
    assert.deepEqual([a.street,a.cargo,a.scale,a.weighed,street.held],[0,0,1,false,false])
    await tap('seal-pick')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).held)
    const lift=await read()
    await picture('offline-foldway-lift')
    const carry=async predicate=>{
      const [x,y]=await page.evaluate(()=>{
        const [l,t,w,h]=window.infinity.game.spot('seal-walk')
        return [l+w/2,t+h/2]
      })
      assert.ok(x>0 && y>0 && x<360 && y<720)
      await pad.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:1}]})
      try {
        await page.waitForFunction(predicate)
        return await read()
      } finally {
        await pad.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
      }
    }
    const scale=await carry(()=>JSON.parse(window.infinity.game.peek()).freight?.brake)
    const b=scale.freight
    assert.deepEqual([b.street,b.cargo,b.scale,b.mass,b.overPan,b.weighed,scale.held],[1,1,1.25,23.4375,true,false,true])
    await page.waitForFunction(()=>!JSON.parse(window.infinity.game.peek()).freight.brake)
    await picture('offline-foldway-scale')
    await tap('drop')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).freight?.weighed)
    const receipt=await read()
    assert.ok(!receipt.held && !receipt.done)
    assert.equal(receipt.freight.mass,12*1.25**3)
    await picture('offline-foldway-receipt')
    const finish=await carry(()=>JSON.parse(window.infinity.game.peek()).done)
    assert.ok(finish.freight.weighed && finish.freight.street===1)
    await picture('offline-foldway-signed')
    await tap('next')
    await enter('fix')
    const home=await read()
    assert.deepEqual([home.land,home.post,home.marked,home.delivered],[1,0,3,true])
    result.foldway={street,lift,scale,receipt,finish,home}
    await unreachable('foldway')
    await tap('call-seal')
    await enter('seal')
    const still=async(site,steps,impact=false)=>{
      await page.waitForFunction(({site,steps,impact})=>{
        const s=JSON.parse(window.infinity.game.peek())
        return s.site===site && s.steps===steps && !s.moving && Boolean(s.impact)===impact
      },{site,steps,impact})
      return read()
    }
    const blank=await still(0,0)
    assert.deepEqual([blank.guest,blank.rest,blank.hand,blank.now],[true,2,1,[1,2,3,4]])
    await tap('hand-turn:4')
    const side=await still(0,1)
    assert.deepEqual([side.hand,side.w,side.now],[0,[5,-1,1],[-4,2,3,1]])
    await picture('offline-seal-side')
    await tap('hand-turn:4')
    const mirror=await still(0,2)
    assert.ok(mirror.done && mirror.hand===-1 && mirror.matched===3)
    await picture('offline-seal-mirror')
    await tap('hand-next')
    const bridge=await still(1,0)
    assert.equal(bridge.rest,4)
    await tap('hand-turn:4')
    const stopped=await still(1,0,true)
    assert.deepEqual(stopped.now,bridge.now)
    assert.deepEqual(stopped.impact.slice(0,2),[0,0])
    assert.ok(Math.abs(stopped.impact[2]-35.876249237)<1e-6)
    await picture('offline-seal-stop')
    const turns=[]
    for(const a of [0,4,4,0]){
      await tap('hand-turn:'+a)
      const pose=await still(1,turns.length+1)
      assert.equal(pose.rest,3-turns.length)
      turns.push(pose)
    }
    const last=turns.at(-1)
    assert.ok(last.done && last.hand===-1 && last.matched===3)
    assert.deepEqual(last.now,mirror.now)
    await picture('offline-seal-prism')
    await tap('hand-exit')
    await enter('fix')
    const again=await read()
    assert.deepEqual([again.delivered,again.land,again.post],[true,1,0])
    result.seal={blank,side,mirror,bridge,stopped,turns,again}
  }
  await unreachable('seal')
  // Handing the solution to an offline recipient must work after a cold launch.
  {
    const link=new URL(url)
    link.hash='w='+result.duet.reply
    await page.goto('about:blank')
    const response=await page.goto(link.href,{waitUntil:'domcontentloaded'})
    assert.equal(response?.fromServiceWorker(),true)
    await enter('inkshadow')
    const read=()=>page.evaluate(()=>JSON.parse(window.infinity.game.peek()))
    const beat=async n=>page.waitForFunction(t=>JSON.parse(window.infinity.game.peek()).beat===t,n)
    await page.waitForFunction(()=>!!window.infinity.game.spot('reply-take'))
    const start=await read()
    const solution=result.inkshadow.stamps.at(-1)
    assert.equal(start.mail,'reply')
    assert.equal(start.beat,0)
    assert.deepEqual(start.old,solution.old)
    assert.deepEqual(start.live,solution.live)
    for(let i=1;i<=4;i++){
      await tap('reply-next')
      await beat(i)
    }
    await picture('offline-duet-reply')
    await tap('reply-take')
    await page.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).mail==='fork')
    const before=await read()
    assert.deepEqual(before.live,solution.live.slice(0,5))
    assert.equal(before.caught,1)
    const delayed=[...before.live,9,9,25,26,27,31]
    for(let i=5;i<delayed.length;i++){
      await tap(delayed[i-1]===delayed[i]?'shadow-wait':'shadow-t'+delayed[i])
      await beat(i)
      const p=await read()
      assert.deepEqual(p.live,delayed.slice(0,i+1))
      assert.equal(p.friend,solution.live[i])
      assert.equal(p.apart,p.live.filter((k,j)=>k!==solution.live[j]).length)
      assert.ok(p.possible && p.shadow===start.old[i] && p.old.length===11)
    }
    const changed=await read()
    assert.ok(changed.solved && changed.caught===2 && changed.apart===5)
    assert.deepEqual(changed.old,start.old)
    await picture('offline-duet-fork')
    await tap('shadow-reset')
    await beat(0)
    assert.deepEqual(await read(),start)
    Object.assign(result.duet,{before,changed,start})
    await unreachable('duet')
  }
  // Redraw both timelines in the offline build. A temporary practice
  // world may return to the current sandbox without replacing its history.
  {
    await page.goto('about:blank')
    const response=await page.goto(url.href,{waitUntil:'domcontentloaded'})
    assert.equal(response?.fromServiceWorker(),true)
    await enter('home')
    await tap('table')
    await enter('sandbox')
    if (!await page.evaluate(()=>!!window.infinity.game.spot('butterfly'))) {
      await tap('menu')
      await tap('tab:0')
    }
    await tap('butterfly')
    await watch('stop','complete')
    const defaultPair=await read()
    assert.deepEqual([defaultPair.practice,defaultPair.count,defaultPair.first,defaultPair.sample,defaultPair.power],[true,361,209,209,300])
    assert.ok(defaultPair.apart>=1)
    await picture('offline-flutter-split')
    await tap('flutter-zero')
    await watch('power',0)
    await watch('stop','complete')
    const control=await read()
    assert.deepEqual([control.first,control.sample,control.apart,control.source],[-1,360,0,defaultPair.source])
    await picture('offline-flutter-zero')
    await tap('flutter-step:1')
    await watch('power',1)
    await watch('stop','complete')
    const small=await read()
    assert.ok(small.apart>0 && small.first===-1)
    await tap('flutter-add')
    await watch('lines',3)
    const pair=await read()
    assert.deepEqual([pair.scene,pair.tick,pair.active,pair.twin,pair.lever],['eight',361,2,1,0])
    await picture('offline-flutter-pair')
    await tap('menu')
    await tap('tab:2')
    await tap('line:1')
    await watch('active',1)
    const twin=await read()
    assert.equal(twin.tick,361)
    assert.notEqual(twin.hash,pair.hash)
    await tap('back')
    await page.waitForFunction(()=>!!window.infinity.game.spot('butterfly'))
    const again=await read()
    assert.equal(again.hash,defaultPair.source)
    result.flutter={defaultPair,control,small,pair,twin,again}
  }
  await unreachable('flutter')
  // The cached build must still be playable after the graphics hardware stops responding.
  {
    const local = new URL(url)
    local.searchParams.set('gpu', 'paper')
    await page.goto('about:blank')
    const response = await page.goto(local.href, { waitUntil: 'domcontentloaded' })
    assert.equal(response?.fromServiceWorker(), true)
    await enter('home')
    await page.waitForFunction(() => JSON.parse(window.infinity.game.stats()).time >= 3.5)
    await tap('wiki')
    const handbook = page.frameLocator('iframe')
    await handbook.locator('#q').fill('纸上星海')
    await handbook.locator('#softdraw').waitFor({ state: 'visible' })
    assert.equal(await handbook.locator('.web-try:visible').count(), 0)
    await picture('offline-paper-book')
    await page.getByRole('button', { name: '返回游戏' }).click()
    await tap('rooms')
    await enter('atlas')
    await page.waitForFunction(() => !JSON.parse(window.infinity.game.stats()).transitioning)
    await picture('offline-paper-atlas')
    const paper = await page.evaluate(async () => {
      const {game, frames, memory} = window.infinity
      const {backend, tier, width, height} = JSON.parse(game.stats())
      const view = document.querySelector('#view')
      if (!(view instanceof HTMLCanvasElement)) throw new Error('Missing game canvas')
      const bytes = view.getContext('2d').getImageData(0, 0, view.width, view.height).data
      const raw = await game.picture()
      let bright = 0, diff = 0
      for (let i = 0; i < bytes.length; i += 4) {
        if (bytes[i] + bytes[i+1] + bytes[i+2] > 300) bright++
        if (bytes[i] !== raw[i] || bytes[i+1] !== raw[i+1] ||
            bytes[i+2] !== raw[i+2] || bytes[i+3] !== raw[i+3]) diff++
      }
      return { backend, tier, width, height, bright, diff, frames, memory: memory(),
        canvas: [view.width, view.height], size: raw.length }
    })
    assert.equal(paper.backend, 'Canvas2D')
    assert.equal(paper.tier, 0)
    assert.equal(paper.diff, 0)
    assert.ok(paper.bright > 250)
    assert.ok(Math.max(paper.width, paper.height) <= 480)
    assert.equal(paper.size, paper.canvas[0] * paper.canvas[1] * 4)
    result.paper = paper
  }
  await unreachable('paper')

  await pad.detach()
  await context.setOffline(false)
  const lab = await page.goto(new URL('lab.html', url).href)
  assert.equal(lab?.status(), 200)
  await page.waitForFunction(() => window.lab?.done, undefined, { timeout: 180000 })
  result.trials = await page.evaluate(() => window.lab.outcomes.map(t => ({ id: t.id, ok: t.ok, same: t.same, hash: t.hash })))
  assert.equal(result.trials.find(t => t.id === 'tide')?.hash, '7d1ab1466ff3320f')
  assert.equal(result.trials.find(t => t.id === 'umbra')?.hash, '51b9e37e5d31f758')
  assert.equal(result.trials.find(t => t.id === 'kin')?.hash, 'b89e411a014838f7')
  assert.equal(result.trials.find(t => t.id === 'prism')?.hash, '0312e8c8fe24128a')
  assert.equal(result.trials.find(t => t.id === 'facets')?.hash, '6c58e4ad5bd668f9')
  assert.equal(result.trials.find(t => t.id === 'horizon')?.hash, '7a85d2829e31f4a7')
  assert.equal(result.trials.find(t => t.id === 'chime')?.hash, 'd5921754ca6c2eda')
  assert.equal(result.trials.find(t => t.id === 'axiom')?.hash,'145b92a6c9a404f9')
  assert.equal(result.trials.find(t=>t.id==='braid')?.hash,'8bf193f2ad8b3e2a')
  assert.equal(result.trials.find(t=>t.id==='ripple')?.hash,'49acfd16b2471eb1')
  assert.equal(result.trials.find(t=>t.id==='reef')?.hash,'03223a6a8702e737')
  assert.equal(result.trials.find(t=>t.id==='sling')?.hash,'65f3b31dcb73ff8d')
  assert.equal(result.trials.find(t=>t.id==='rain')?.hash,'789d4beb7d43ec34')
  assert.equal(result.trials.find(t=>t.id==='photon')?.hash,'9c286bdb6ab662e7')
  assert.equal(result.trials.find(t=>t.id==='bezel')?.hash,'f13b36f2f189ccd1')
  assert.equal(result.trials.find(t=>t.id==='aural')?.hash,'a43a1fc9c2bc7451')
  assert.equal(result.trials.find(t=>t.id==='sonar')?.hash,'0ade34b2a8cb16cf')
  assert.equal(result.trials.find(t=>t.id==='undertow')?.hash,'0f9c200b449aa2ff')
  assert.equal(result.trials.find(t=>t.id==='meridian')?.hash,'d756dfa2fd4229b8')
  assert.equal(result.trials.find(t=>t.id==='dark-star')?.hash,'c9fb339f920435bd')
  assert.equal(result.trials.find(t=>t.id==='armillary')?.hash,'52f9a8593ab936d3')
  assert.equal(result.trials.find(t=>t.id==='spin')?.hash,'ab8c692bc4215a12')
  assert.equal(result.trials.find(t=>t.id==='detour')?.hash,'7035580c9c31ccca')
  assert.equal(result.trials.find(t=>t.id==='narrows')?.hash,'24000becec071245')
  assert.equal(result.trials.find(t=>t.id==='returning')?.hash,'3cff55c93bede970')
  assert.equal(result.trials.find(t=>t.id==='caustic')?.hash,'d8b2b304dfa7ceaf')
  assert.equal(result.trials.find(t=>t.id==='twins')?.hash,'73ae93d19d053785')
  assert.equal(result.trials.find(t=>t.id==='righting')?.hash,'674d92a107f3cccc')
  assert.equal(result.trials.find(t=>t.id==='lesson')?.hash,'9c040f42dc8fd07a')
  assert.equal(result.trials.find(t=>t.id==='parallax')?.hash,'4b424907009e4ffe')
  assert.equal(result.trials.find(t=>t.id==='library')?.hash,'c90c8b19acdb3a23')
  assert.equal(result.trials.find(t=>t.id==='fix')?.hash,'06900c230a03bd9d')
  assert.equal(result.trials.find(t=>t.id==='foldway')?.hash,'1db05ee574d86298')
  assert.equal(result.trials.find(t=>t.id==='seal')?.hash,'8c5c2eb9b708a471')
  assert.equal(result.trials.find(t=>t.id==='flutter')?.hash,'bb5b92dda12eb041')
  assert.equal(result.trials.find(t=>t.id==='dayfall')?.hash,'6f7830c2aba89e2c')
  assert.equal(result.trials.find(t=>t.id==='infall')?.hash,'b5eee45d76ecf3f7')
  assert.equal(result.trials.find(t=>t.id==='windpost')?.hash,'9f3bc582b2be8e61')
  assert.equal(result.trials.find(t=>t.id==='airmail')?.hash,'e517e339a6ec9bb5')
  assert.equal(result.trials.find(t=>t.id==='inkwalk')?.hash,'68004ff3f5b70584')
  assert.equal(result.trials.find(t=>t.id==='inkshadow')?.hash,'95d4276e93466312')
  assert.equal(result.trials.find(t=>t.id==='duet')?.hash,'e19ba3ec33f5fc3b')
  assert.ok(result.trials.length >= 75 && result.trials.every(t => t.ok && t.same))
  assert.ok((await page.locator('#words').textContent()).includes(result.build))
  await picture('lab')
  assert.deepEqual(result.errors, [])
  console.log(result.build, result.trials.length, '项实验、碰撞、离线重开、渡星会合、光邮三影、换尺、离线寄题、遇险倒行、潮汐点灯、三城同刻、指星、拓印、合唱时钟、星路、相位海、绘海、一箭双界、星雨、指尖测光、归光钟、悬钟、叩门、听见第四维、盲听寻址、逆潮、双灯求救、第七星、四次补拍、暗星天平、万象星盘、再转一圈、断星来信、引力渡口、先到的我、一星五影、双生星港与无火转身通过')
  result.complete = true
} catch (e) {
  result.errors.push(String(e))
  console.error(result.errors, (await page.locator('body').innerText({ timeout: 4000 }).catch(() => '')).slice(0, 120))
  await page.screenshot({ path: join(out, 'failed.png'), timeout: 9000 }).catch(() => {})
  throw e
} finally {
  await writeFile(join(out, 'live.json'), JSON.stringify(result, null, 2) + '\n')
  await browser.close()
}
