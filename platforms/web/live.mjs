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
  if (['past','home','filter','offline','offline-route','offline-guest','offline-crystal','offline-impression'].includes(name)) {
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
      const options=Array.from({length:81},(_,i)=>[1,3,9,27].map(q=>Math.floor(i/q)%3-1))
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
    await page.touchscreen.tap(...await point.jsonValue())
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
  assert.ok(result.trials.length >= 51 && result.trials.every(t => t.ok && t.same))
  assert.ok((await page.locator('#words').textContent()).includes(result.build))
  await picture('lab')
  assert.deepEqual(result.errors, [])
  console.log(result.build, result.trials.length, '项实验、碰撞、离线重开、渡星会合、光邮三影、换尺、离线寄题、遇险倒行、潮汐点灯、三城同刻、指星、拓印、合唱时钟、星路、相位海、绘海、一箭双界、星雨、指尖测光、归光钟、悬钟、叩门、听见第四维、盲听寻址、逆潮与双灯求救通过')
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
