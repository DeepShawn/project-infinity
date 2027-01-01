import { readFile, writeFile } from 'node:fs/promises'
import { expect, test } from '@playwright/test'
import { Game } from './game'

test.describe('整段飞行', () => {
// A long flight, drawn by a processor and not by a graphics card: the smaller the picture, the sooner it is over.
test.use({ viewport: { width: 270, height: 480 } })
test('探索：一触之后，从宇宙网落到一颗行星的地面', async ({ page }, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const start = await g.peek()
  expect(Number(start.lg)).toBeGreaterThan(24)
  await g.tap('core')
  // One flight through all scales, without a loading screen: the height only ever falls.
  let last = Number(start.lg)
  await expect.poll(async () => {
    const p = await g.peek(), lg = Number(p.lg)
    expect(lg).toBeLessThan(last + 0.8)
    last = lg
    return p.feet === true && p.flying === false && lg < 0.6
  }, { timeout: 200_000, intervals: [250] }).toBe(true)
  await page.waitForTimeout(1500)
  const [dark, middle, bright] = await g.shades()
  expect(dark).toBeLessThan(0.7)
  expect(middle + bright).toBeGreaterThan(0.3)
  await page.screenshot({ path: info.outputPath('ground.png') })
  // The law stands within reach, and opens its first room.
  await g.tap('core')
  await g.reaches('chamber')
  // A law room shares its solver with the star atlas. Pause has to freeze
  // both the traveller and the guide, even while the worker finishes.
  await g.tap('pause')
  await g.tap('m2')
  await expect.poll(async () => Number((await g.peek()).guideTick)).toBeGreaterThan(0)
  await g.tap('pause')
  const paused = await g.peek()
  const frame = await g.frames()
  await expect.poll(() => g.frames()).toBeGreaterThan(frame + 3)
  expect((await g.peek()).guideTick).toBe(paused.guideTick)
  await g.tap('m2')
  await expect.poll(async () => (await g.peek()).guide).toBe(false)
  g.clean()
})
})

test('探索的第一幅画面 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const n = await g.frames()
  await expect.poll(() => g.frames()).toBeGreaterThan(n + 12)
  const [dark, middle, bright] = await g.shades()
  expect(dark).toBeGreaterThan(0.2)
  expect(middle + bright).toBeGreaterThan(0.01)
  g.clean()
})

test('探索：双指撑开就缩小自己，刻度尺也行', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '多点触控由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const { width, height } = page.viewportSize()!
  const a = Number((await g.peek()).lg)
  await g.spread([width * 0.45, height * 0.45], 30, 130, 300)
  const b = Number((await g.peek()).lg)
  expect(b).toBeLessThan(a - 0.2)
  const r = await g.spot('ruler')
  await g.drag([r.x + r.w / 2, r.y + r.h / 2], [r.x + r.w / 2, r.y + r.h * 0.8], 1500)
  expect(Number((await g.peek()).lg)).toBeLessThan(b - 0.3)
  g.clean()
})

test('拍照得到一张真正的 PNG', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '下载事件只在 Chromium 中检查')
  const g = await new Game(page, info).open()
  await g.tap('explore')
  await g.reaches('explore')
  const eye = await g.spot('photo')
  // The world can run at a lower resolution than the output canvas.
  // Make that distinction mandatory, including on a fast machine.
  const canvas = await page.evaluate(() => {
    const view = document.querySelector<HTMLCanvasElement>('#view')!
    const game = (window as unknown as { infinity: { game: { memory_warning(): void } } }).infinity.game
    game.memory_warning()
    return { width: view.width, height: view.height }
  })
  await expect.poll(async () => (await g.stats()).width).toBeLessThan(canvas.width)
  const scene = await g.stats()
  expect(scene.height).toBeLessThan(canvas.height)
  const file = page.waitForEvent('download')
  await g.tap('photo')
  const f = await file
  expect(f.suggestedFilename()).toMatch(/^掌中无限-.+\.png$/)
  await f.saveAs(info.outputPath('photo.png'))
  // The world and a caption, without the buttons and without the flash of the shutter.
  const png = (await readFile(info.outputPath('photo.png'))).toString('base64')
  const seen = await page.evaluate(async ([b, x, y, w, h]) => {
    const i = await createImageBitmap(new Blob([Uint8Array.from(atob(b as string), (c) => c.charCodeAt(0))]))
    const c = new OffscreenCanvas(i.width, i.height).getContext('2d')!
    c.drawImage(i, 0, 0)
    const k = i.width / innerWidth
    const light = (x: number, y: number, w: number, h: number) => { const d = c.getImageData(x * k, y * k, w * k, h * k).data; let n = 0; for (let j = 0; j < d.length; j += 4) n = Math.max(n, d[j]! + d[j + 1]! + d[j + 2]!); return n }
    return { button: light(x as number, y as number, w as number, h as number), caption: light(0, innerHeight - 60, innerWidth, 60), width: i.width, height: i.height }
  }, [png, eye.x, eye.y, eye.w, eye.h] as const)
  expect(seen.button).toBeLessThan(120)
  expect(seen.caption).toBeGreaterThan(400)
  await info.attach('photo.json', { body: JSON.stringify({ scene, canvas, seen }), contentType: 'application/json' })
  expect(seen).toMatchObject(canvas)
  expect(await page.locator('#view').evaluate((v: HTMLCanvasElement) => ({ width: v.width, height: v.height }))).toEqual(canvas)
  g.clean()
})

test('图形设备被收走后自动恢复，反复丢失则改用 WebGL 2 @gpu', async ({ page }, info) => {
  test.skip(!info.project.name.includes('webgpu'), '只与 WebGPU 有关')
  await page.addInitScript(() => {
    const a = (globalThis as unknown as { GPUAdapter: { prototype: { requestDevice(...x: unknown[]): Promise<object> } } }).GPUAdapter.prototype
    const real = a.requestDevice
    // What a browser says when the driver has crashed, or when a phone needed the memory for something else.
    a.requestDevice = async function (...x) {
      const d = await real.apply(this, x)
      const lost = new Promise((r) => setTimeout(() => r({ reason: 'unknown', message: '测试：设备被收走' }), 1200))
      Object.defineProperty(d, 'lost', { value: lost })
      return d
    }
  })
  const g = await new Game(page, info).open()
  await expect.poll(async () => (await g.stats().catch(() => null))?.backend, { timeout: 60_000 }).toBe('Gl')
  await expect.poll(() => g.frames().catch(() => 0)).toBeGreaterThan(10)
  expect(await page.evaluate(() => Number(sessionStorage.getItem('losses')))).toBe(2)
  expect(await g.screen()).toBe('home')
})

/** A meadow of another universe, in the morning, with a herd in front. */
const MEADOW = '4oieVwHcHPEtiQExAUFERFKCAQYAAAGAgAgBBlkBagEBAgAB94Iz8TUR6T-TdRxwokuWPwlk7y3b4OM_AAYBAdAICQAXAQnwP5N44XqnEUUJKAhYMS4UEOLjvwgQECscZ3m7Euk_AAAAQOF6lD8'
type Beast = { name: string; age: number; mass: number }
type Me = { mood: string; speed: number; dead: boolean; at: [number, number]; time: number }

test.describe('动物', () => {
test.use({ viewport: { width: 300, height: 600 } })
test('动物：点一只，把整群拖回首代代表，再成为它、奔跑、倒流 @gpu @expedition', async ({ page, browserName }, info) => {
  test.slow()
  test.skip(browserName !== 'chromium', '按住与拖动由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open('', `#w=${MEADOW}`)
  await g.reaches('explore')
  const see = async () => (await g.peek()) as unknown as { beasts: [number, number]; beast: [number, number] | null; pet: Beast | null; me: Me | null }
  // Plants, evolution, bones: all of it is worked out here, before the first animal can be drawn.
  await expect.poll(async () => { const p = await see(); return p.beasts[1] > 0 && p.beast !== null }, { timeout: 120_000 }).toBe(true)
  const { width, height } = page.viewportSize()!
  await expect.poll(async () => {
    const at = (await see()).beast
    if (at) await (info.project.name === 'desktop' ? page.mouse.click(at[0] * width, at[1] * height) : page.touchscreen.tap(at[0] * width, at[1] * height))
    await page.waitForTimeout(400)
    return (await see()).pet !== null
  }, { timeout: 60_000 }).toBe(true)
  await page.screenshot({ path: info.outputPath('card.png') })
  // Back to the first ancestor: another body, another weight.
  const now = (await see()).pet!
  expect(now.age).toBe(1)
  const l = await g.spot('line')
  await g.drag([l.x + l.w - 8, l.y + l.h / 2], [l.x + 4, l.y + l.h / 2], 600)
  const then = (await see()).pet!
  expect(then.age).toBeLessThan(0.05)
  expect(Math.abs(Math.log(then.mass / now.mass))).toBeGreaterThan(0.05)
  await page.screenshot({ path: info.outputPath('ancestor.png') })
  // In its body: it runs where the thumb pushes.
  await g.tap('become')
  await expect.poll(async () => (await see()).me !== null).toBe(true)
  const from = (await see()).me!
  await g.drag([width * 0.22, height * 0.76], [width * 0.22, height * 0.64], 5000)
  const to = (await see()).me!
  expect(Math.hypot(to.at[0] - from.at[0], to.at[1] - from.at[1])).toBeGreaterThan(3)
  await page.screenshot({ path: info.outputPath('ride.png') })
  // And time can be taken back.
  const u = await g.spot('undo')
  await g.drag([u.x + u.w / 2, u.y + u.h / 2], [u.x + u.w / 2 + 1, u.y + u.h / 2], 1500)
  expect((await see()).me!.time).toBeLessThan(to.time)
  await g.tap('back')
  await expect.poll(async () => (await see()).me === null).toBe(true)
  await g.reaches('explore')
  g.clean()
})
})

/** The first living world of another universe, seen from above, in the morning. */
const GLOBE = '4oieVwE4ZsYWiwEzAUFERFKEAQcAAAGAgAQBBOMBALMCAQEDAAGODQtZ2O6AP-Tc86egRK8_38hywm3w7z8ABgECHUAHCQAXAQnwP5gHrabG5FwIMQARIAAQEgA'
type Folk = { year: number; people: number; signs: number; waits: boolean; shown: boolean; open: boolean; pick: number | null; town: [number, number] | null }

test.describe('文明', () => {
test.use({ viewport: { width: 300, height: 600 } })
test('编年：拖动一万两千年，给一座城一个征兆，历史从那里重活；离开再来，它还在 @gpu', async ({ page, browserName }, info) => {
  test.slow()
  test.skip(browserName !== 'chromium', '按住与拖动由 Chromium 的调试协议产生')
  const g = await new Game(page, info).open('', `#w=${GLOBE}`)
  await g.reaches('explore')
  const folk = async () => (await g.peek()).folk as unknown as Folk | null
  // A worker lets them live through twelve thousand years, and draws the map of their lands.
  await expect.poll(async () => (await folk())?.shown, { timeout: 120_000 }).toBe(true)
  await g.tap('annals-on')
  await expect.poll(async () => (await folk())!.open).toBe(true)
  const c = await g.spot('years')
  const at = (k: number): [number, number] => [c.x + c.w * k, c.y + c.h * 0.5]
  await g.drag(at(0.95), at(0.6), 200)
  const late = (await folk())!
  expect(late.year).toBeGreaterThan(5500)
  await page.screenshot({ path: info.outputPath('late.png') })
  await g.drag(at(0.6), at(0.4), 200)
  const early = (await folk())!
  expect(early.year).toBeLessThan(late.year - 1000)
  expect(early.people).toBeLessThan(late.people)
  // A town on the turning globe.
  const { width, height } = page.viewportSize()!
  await expect.poll(async () => {
    const t = (await folk())!.town
    if (t) await page.touchscreen.tap(t[0] * width, t[1] * height)
    await page.waitForTimeout(400)
    return (await folk())!.pick
  }, { timeout: 60_000 }).not.toBe(null)
  // The seal has to be held until it falls. A tap sends both of its events at once: on a slow
  // machine every answer to a slower finger takes a whole picture, and it would really hold.
  const seal = await g.spot('seal:2')
  const mid: [number, number] = [seal.x + seal.w / 2, seal.y + seal.h / 2]
  await g.tap('seal:2')
  expect((await folk())!.signs).toBe(0)
  await expect.poll(async () => { if ((await folk())!.signs === 0) await g.drag(mid, mid, 4000); return (await folk())!.signs }, { timeout: 60_000 }).toBe(1)
  await expect.poll(async () => (await folk())!.waits, { timeout: 60_000 }).toBe(false)
  await page.screenshot({ path: info.outputPath('sign.png') })
  // Another visit finds the world as one has left it, until one takes the sign back.
  await g.tap('annals-shut')
  await g.tap('back')
  await g.reaches('home')
  await page.goto('about:blank')
  await g.open('', `#w=${GLOBE}`)
  await expect.poll(async () => { const f = await folk(); return f?.shown && !f.waits ? f.signs : -1 }, { timeout: 120_000 }).toBe(1)
  await g.tap('annals-on')
  await g.tap('sign-mark:0')
  await g.tap('recall')
  await expect.poll(async () => { const f = (await folk())!; return f.waits ? -1 : f.signs }, { timeout: 60_000 }).toBe(0)
  g.clean()
})
})

type Pedigree = {ready:boolean;questions:number;index:number;found:boolean;feedback:string;angle:number;age:number;slots:number[];mass:number[];leg:number[];vertices:number[];help:boolean}
type Body = {beast:[number,number]|null;pet:Beast|null;me:(Me & {mass:number;leg:number;source:number[];ancestral:boolean})|null;oldShape:boolean}

// The returning arrow also opens the Wiki after a long hold. Stamp the
// two inputs when the driver actually sends them, without waiting for a
// busy renderer to finish drawing the preceding frame. Inspect the events
// Chromium delivered before accepting a return to the present-day body.
async function leaveAncestor(g:Game) {
  const page=g.page
  const r=await g.spot('back')
  const c=await page.context().newCDPSession(page)
  const log=await page.evaluateHandle(()=>{
    const events:{type:string,time:number,seen:number,real:boolean,id:number}[]=[]
    const record=(e:PointerEvent)=>{
      events.push({type:e.type,time:e.timeStamp,seen:performance.now(),real:e.isTrusted,id:e.pointerId})
    }
    for(const k of ['pointerdown','pointerup','pointercancel'] as const)
      document.addEventListener(k,record,{once:true,capture:true})
    return events
  })
  try {
    const start=Date.now()
    const press=c.send('Input.dispatchTouchEvent',{type:'touchStart',timestamp:start/1000,
      touchPoints:[{id:1,x:r.x+r.w/2,y:r.y+r.h/2}]})
    const release=new Promise<void>(resolve=>setTimeout(resolve,90)).then(async()=>{
      await c.send('Input.dispatchTouchEvent',{type:'touchEnd',timestamp:Date.now()/1000,touchPoints:[]})
    })
    await Promise.all([press,release])
    const events=await log.jsonValue()
    console.log('kin navigation',JSON.stringify(events))
    expect(events.map(e=>e.type)).toEqual(['pointerdown','pointerup'])
    expect(events.every(e=>e.real&&e.id===events[0]!.id)).toBe(true)
    const duration=events[1]!.time-events[0]!.time
    expect(duration).toBeGreaterThan(0)
    expect(duration).toBeLessThan(600)
  } finally {
    await c.detach()
    await log.dispose()
  }
}

test('一身两祖：沿两个参数的来源找第一次重逢，带回真实身体 @gpu @expedition',async({page,browserName},info)=>{
  test.slow()
  const g=new Game(page,info)
  const offline=browserName==='chromium' && !g.webgpu
  if(offline){
    await g.open('&sw=1')
    await page.waitForFunction(()=>navigator.serviceWorker.controller?.state==='activated')
    await page.context().setOffline(true)
  }
  await g.open(offline?'&sw=1&visit=kin':'',`#w=${MEADOW}`)
  if(offline)expect(await page.evaluate(()=>navigator.onLine)).toBe(false)
  const visit=async()=>await g.peek() as unknown as Body
  const kin=async()=>await g.peek() as unknown as Pedigree
  await g.reaches('explore')
  const {width,height}=page.viewportSize()!
  await expect.poll(async()=>{
    const view=await visit()
    if (view.pet) return true
    if(view.beast) await page.touchscreen.tap(view.beast[0]*width,view.beast[1]*height)
    return false
  },{timeout:135_000}).toBe(true)
  await g.fits(['family','become'])
  await g.capture('family')
  await g.tap('family')
  await g.reaches('kin')
  await expect.poll(async()=> (await kin()).ready,{timeout:120_000}).toBe(true)
  await g.settle()
  const fields=['kin-back','kin-help','kin-turn','kin-line','kin-before','kin-after','kin-pair','kin-mark']
  await g.fits(fields)
  await g.capture('today')
  const initial=await kin()
  expect(initial.age).toBe(44)
  expect(initial.vertices).toHaveLength(1)
  expect(initial.vertices[0]).toBeGreaterThan(60)
  expect(initial.questions).toBeGreaterThan(1)
  await g.tap('kin-mark')
  await expect.poll(async()=> (await kin()).feedback).toContain('Present')
  expect((await kin()).found).toBe(false)
  await g.tap('kin-help')
  await expect.poll(async()=> (await kin()).help).toBe(true)
  await g.settle(0.25)
  await g.capture('guide')
  await g.tap('kin-understood')
  await expect.poll(async()=> (await kin()).help).toBe(false)
  const turn=await g.spot('kin-turn')
  if (browserName==='chromium'){
    await g.drag([turn.x+turn.w*0.32,turn.y+turn.h*0.5],[turn.x+turn.w*0.56,turn.y+turn.h*0.5],150)
    await expect.poll(async()=> Math.abs((await kin()).angle-initial.angle)).toBeGreaterThan(0.12)
  }
  await g.tap('kin-pair')
  await expect.poll(async()=> (await kin()).index).toBe(1)
  const l=await g.spot('kin-line')
  await page.touchscreen.tap(l.x+1,l.y+l.h/2)
  await expect.poll(async()=> (await kin()).age).toBe(1)
  await g.tap('kin-pair')
  await expect.poll(async()=> (await kin()).index).toBe(2)
  await expect.poll(async()=> (await kin()).age).toBe(44)
  // Step left, reading identities just as on the chart. No stored answer.
  let apart=false
  for(let age=43;age>=1;age--){
    await g.tap('kin-before')
    await expect.poll(async()=> (await kin()).age).toBe(age)
    const now=await kin()
    if(now.slots[0]!==now.slots[1]){
      if(!apart){
        await g.tap('kin-mark')
        await expect.poll(async()=> (await kin()).feedback).toContain('Separate')
        expect((await kin()).vertices).toHaveLength(2)
        await g.capture('apart')
        if(browserName==='chromium'){
          await page.setViewportSize({width:740,height:340})
          await g.settle(0.3)
          await g.fits(fields)
          await g.capture('turned')
          await page.setViewportSize({width,height})
          await g.settle(0.3)
        }
        apart=true
      }
    }else if(apart) break
  }
  const found=await kin()
  expect(apart).toBe(true)
  expect(found.slots[0]).toBe(found.slots[1])
  expect(found.mass[0]).toBe(found.mass[1])
  await g.tap('kin-mark')
  await expect.poll(async()=> (await kin()).found).toBe(true)
  await g.settle(0.25)
  await g.capture('ancestor-found')
  await g.tap('kin-wear')
  await g.reaches('explore')
  await expect.poll(async()=> (await visit()).me?.ancestral).toBe(true)
  const rider=(await visit()).me!
  expect(rider.source).toEqual([found.age,found.slots[0]])
  expect(rider.mass).toBeCloseTo(found.mass[0]!,6)
  expect(rider.leg).toBeCloseTo(found.leg[0]!,6)
  expect((await visit()).pet).toBeNull()
  await g.settle(0.45)
  await g.capture('borrowed')
  if(offline){
    await g.drag([width*0.24,height*0.73],[width*0.24,height*0.58],4800)
    const walked=(await visit()).me!
    expect(Math.hypot(walked.at[0]-rider.at[0],walked.at[1]-rider.at[1])).toBeGreaterThan(1)
    expect(walked.source).toEqual(rider.source)
  }
  if(offline)await leaveAncestor(g)
  else await g.tap('back')
  await expect.poll(async()=> (await visit()).me).toBeNull()
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  await expect.poll(async()=> (await visit()).oldShape).toBe(false)
  if(offline)await g.capture('returned-body')
  console.log('kin',found.age,found.slots,'mass',rider.mass,'leg',rider.leg)
  g.clean()
})

test('地平线 · 直接落地，步行转身时土壤与草木共用工作线程 @expedition @gpu',async({page,browserName},info)=>{
  test.slow()
  type Row={frame:number;ms:number;solid:boolean;streaming:[number,number,number,number,number];stance:number[]}
  const g=await new Game(page,info).open('', '#w='+MEADOW)
  await g.reaches('explore')
  const samples:Row[]=[]
  const read=()=>page.evaluate(()=>{
    const {infinity:i}=window as unknown as {infinity:{frames:number;game:{peek():string}}}
    const {solid,streaming,stance}=JSON.parse(i.game.peek())
    return {frame:i.frames,ms:performance.now(),solid,streaming,stance} as Row
  })
  const ready=async()=>{
    const r=await read()
    samples.push(r)
    const [tiles,drawn,,,groves]=r.streaming
    return r.solid && tiles>0 && drawn>0 && groves>0
  }
  const wait=()=>expect.poll(ready,{timeout:130_000,intervals:[45,85,150]}).toBe(true)
  await wait()
  await g.capture('landed')
  const from=await read()
  const {width:w,height:h}=page.viewportSize()!
  if(browserName==='chromium'){
    await g.drag([w*0.22,h*0.74],[w*0.22,h*0.61],2300)
    await wait()
    const moved=await read()
    const d=(a:Row,b:Row,start:number)=>Math.hypot(...a.stance.slice(start,start+3).map((q,i)=>q-b.stance[start+i]!))
    expect(d(moved,from,0)).toBeGreaterThan(0.3)
    await g.drag([w*0.72,h*0.61],[w*0.42,h*0.62],200)
    await wait()
    const turned=await read()
    expect(d(turned,moved,3)).toBeGreaterThan(0.05)
    await g.capture('turned')
  }
  const peak=Math.max(...samples.map(s=>s.streaming[2]))
  for(const r of samples){
    expect(r.streaming.every(x=>Number.isInteger(x) && x>=0)).toBe(true)
    expect(r.streaming[1]).toBeLessThanOrEqual(r.streaming[0])
    expect(r.streaming[3]).toBeLessThanOrEqual(11)
  }
  expect(peak).toBeLessThanOrEqual(16)
  console.log('horizon observation',from.frame,'peak in flight',peak,from.streaming)
  await writeFile(info.outputPath('horizon.json'),JSON.stringify({from,peak,samples},null,2)+'\n')
  g.clean()
})

test('地表路标 · 城镇与金色引力目标都能单独点击 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('', '#w='+MEADOW)
  await g.reaches('explore')
  await expect.poll(async()=>Boolean((await g.peek()).solid),{timeout:130_000}).toBe(true)
  const group=await g.fits(['core','ruler','city-road','time','annals-on'])
  const [core,ruler,road]=group
  expect(core!.x+core!.w).toBeLessThanOrEqual(ruler!.x)
  expect(core!.y).toBeGreaterThan(road!.y+road!.h)
  await info.attach('bearing.json',{body:JSON.stringify(group),contentType:'application/json'})
  // Sample a completed frame at each end. The laboratory and both GPU
  // paths report indices in groups of 16² quads and two outer skirts.
  const terrain = async (name: string) => {
    const handle = await page.waitForFunction(() => {
      const game=(window as unknown as {infinity:{game:{stats():string}}}).infinity.game
      const s=JSON.parse(game.stats())
      if(s.transitioning || !(s.terrainDrawn>0)) return null
      return {backend:s.backend,tiles:s.terrain,drawn:s.terrainDrawn,
        total:s.pieceLimit,kept:s.pieces,indices:s.terrainIndices}
    },undefined,{timeout:60_000})
    const s=await handle.jsonValue()
    await handle.dispose()
    if(!s)throw Error('地形读数缺失 '+name)
    expect(s.backend).toBe(g.webgpu?'BrowserWebGpu':'Gl')
    expect(s.total%4).toBe(0)
    expect(s.total).toBeLessThanOrEqual(4*s.tiles)
    expect(s.kept).toBeLessThanOrEqual(s.total)
    expect(s.kept).toBeGreaterThanOrEqual(s.drawn)
    expect(s.kept).toBeLessThanOrEqual(4*s.drawn)
    expect(s.indices).toBe(s.kept*1728)
    console.log('Terrain',name,JSON.stringify(s))
    await info.attach(name+'.json',{body:JSON.stringify(s),contentType:'application/json'})
  }
  await terrain('origin')
  await g.capture('junction')
  // Alternate the physical targets across layouts, including a narrow
  // phone on the formerly obstructed route.
  const follow=['small-phone','sideways','iphone-webgl','phone-webgpu'].includes(info.project.name)
  // On this planet the target can already be at eye level. The pointer-up
  // handler sets the correct flight goal synchronously in App::react, then
  // the next step may finish it. Observe the actual event on the view after
  // the game's listener, including the release point in CSS pixels.
  const sample=await page.evaluateHandle(()=>{
    const game=(window as unknown as {infinity:{game:{peek():string}}}).infinity.game
    const state=()=>JSON.parse(game.peek()) as {flying:boolean;following:boolean;feet:boolean;lg:number}
    const flight={before:state(),up:null as null|{x:number;y:number;after:ReturnType<typeof state>}}
    document.querySelector<HTMLCanvasElement>('#view')!.addEventListener('pointerup',e=>{
      flight.up={x:e.clientX,y:e.clientY,after:state()}
    },{once:true})
    return flight
  })
  await g.tap(follow?'core':'city-road')
  const flight=await sample.jsonValue()
  await sample.dispose()
  await info.attach('takeoff.json',{body:JSON.stringify(flight),contentType:'application/json'})
  expect(flight.before).toMatchObject({flying:false,following:false,feet:true})
  const target=(follow?core:road)!
  expect(Math.abs(flight.up!.x-target.x-target.w/2)).toBeLessThanOrEqual(1)
  expect(Math.abs(flight.up!.y-target.y-target.h/2)).toBeLessThanOrEqual(1)
  expect(flight.up!.after).toMatchObject({flying:true,following:follow})
  // Do not accept a merely correct first frame. Finish the route and
  // interact with the destination through the actual canvas. This address
  // starts at the correct altitude, but the last walk and turn still run.
  await expect.poll(()=>g.peek(),{timeout:150_000}).toMatchObject({
    flying:false,following:false,landing:false,feet:true,solid:true,
  })
  await terrain('arrival')
  if(follow){
    // The interactive rings include an instruction beneath them. A diamond
    // with a square hit area still points along the route.
    const stone=await g.spot('core')
    expect(stone.h).toBeGreaterThan(stone.w)
    await g.capture('at-law')
    await g.tap('core')
    await g.reaches('chamber')
    await g.spot('pause')
  }else{
    await g.spot('city-record')
    expect(await g.peek()).toMatchObject({folk:{local:{here:true}}})
    await g.tap('city-record')
    await expect.poll(()=>g.peek()).toMatchObject({folk:{open:true}})
  }
  await g.capture(follow?'chamber':'chronicle')
  g.clean()
})
