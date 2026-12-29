import { execFile } from 'node:child_process'
import { readFile, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { createHash } from 'node:crypto'
import { promisify } from 'node:util'
import { devices, expect, test, type TestInfo } from '@playwright/test'
import { Game } from './game'
import { tune } from './clock'
import { calibratedCoast } from './returns'
import { starPrint } from './plates'

// Read the actual capture. Use two touch targets to locate the grid after
// a resize, without taking coordinates or bit values from the game state.
async function readGrid(g: Game, surface: Buffer) {
  const head = await g.spot('stamp-back')
  const row = await g.spot('stamp-part:0')
  const u = head.w / 72
  const square = (row.y - head.y) / u < 220 && row.x - head.x < 100 * u
  const wide = row.x - head.x > 100 * u
  const x = head.x + u * (wide ? 127 : square ? 48 : 155)
  const y = head.y + u * (wide ? 164 : square ? 98 : 152)
  const step = u * (wide ? 82 : square ? 47 : 71) * 0.215
  return g.page.evaluate(async ({ x, y, step, png }) => {
    const pic = await createImageBitmap(new Blob([Uint8Array.from(atob(png), c => c.charCodeAt(0))]))
    const canvas = document.createElement('canvas')
    const width = canvas.width = pic.width
    const height = canvas.height = pic.height
    const ctx = canvas.getContext('2d')!
    ctx.drawImage(pic, 0, 0)
    pic.close()
    const pixels = ctx.getImageData(0, 0, width, height).data
    const dx = width / innerWidth, dy = height / innerHeight
    let binary = ''
    for (let i = 0; i < 64; i++) {
      const cx = Math.floor((x + (i % 8 - 3.5) * step) * dx)
      const cy = Math.floor((y + ((i >> 3) - 3.5) * step) * dy)
      const r = Math.max(1, Math.floor(0.20 * step * Math.min(dx, dy)))
      let peak = 0
      for (let a = -r; a <= r; a++) for (let b = -r; b <= r; b++) {
        const j = ((cy + a) * width + cx + b) * 4
        peak = Math.max(peak, pixels[j]! + pixels[j+1]! + pixels[j+2]!)
      }
      if (!Number.isFinite(peak) || (peak > 350 && peak < 490)) throw new Error('星印明暗不清 ' + i)
      binary += peak >= 490 ? '1' : '0'
    }
    return binary.match(/.{4}/g)!.map(v => parseInt(v, 2).toString(16)).join('')
  }, { x, y, step, png: surface.toString('base64') })
}

type Stamp = {
  code: string; peer: string | null; changes: number; items: number; level: number;
  page: number; pages: number; flip: boolean; tag: string; visible: string | null; omitted: boolean;
}

async function markState(g: Game): Promise<Stamp> {
  const state = (await g.peek() as unknown as { stamp: Stamp | null }).stamp
  if (!state) throw new Error('星印未展开')
  return state
}

async function seeMark(g: Game, name: string, compare: boolean): Promise<Stamp> {
  const before = await g.peek()
  expect(before).toMatchObject({ preview: compare, stamp: null })
  await g.tap('postmark')
  const fields = ['stamp-back', 'stamp-part:0']
  if (compare) fields.push('stamp-flip')
  await g.fits(fields)
  const mark = await markState(g)
  expect(mark).toMatchObject({
    code: expect.stringMatching(/^[0-9a-f]{16}$/),
    tag: '', page: 0, flip: false, visible: mark.code,
    peer: compare ? expect.stringMatching(/^[0-9a-f]{16}$/) : null,
  })
  expect(mark.items).toBeGreaterThan(0)
  await g.capture(name, async image => { expect(await readGrid(g, image)).toBe(mark.code) })
  return mark
}

async function closeMark(g: Game) {
  await g.tap('stamp-back')
  await expect.poll(() => g.peek()).toMatchObject({ stamp: null, confirm: false })
}

async function review(g: Game) {
  await g.tap('inbox')
  await g.tap('journey')
  await g.reaches('journey')
}
async function openFile(g: Game, path: string) {
  await g.tap('inbox')
  const choose = g.page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await choose).setFiles(path)
  await g.reaches('journey')
}

test('行囊小屏触控、旋转与退出 @layout', async ({ page }, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  await review(g)
  expect(await g.peek()).toMatchObject({ preview: false, confirm: false, exportable: true, drafts: 0, bodies: 0 })
  const sizes = [page.viewportSize()!]
  if (info.project.name === 'phone-webgl') sizes.push({ width: 568, height: 320 }, { width: 390, height: 390 }, { width: 300, height: 540 })
  for (const v of sizes) {
    await page.setViewportSize(v)
    for (const key of ['pack', 'back', 'postmark']) {
      const r = await g.spot(key)
      expect(r.x).toBeGreaterThanOrEqual(-1)
      expect(r.y).toBeGreaterThanOrEqual(-1)
      expect(r.x+r.w).toBeLessThanOrEqual(v.width + 1)
      expect(r.y+r.h).toBeLessThanOrEqual(v.height + 1)
    }
    await page.screenshot({ path: info.outputPath(`journey-${v.width}.png`) })
    const full = await seeMark(g, `postmark-${v.width}-${v.height}`, false)
    await g.tap('stamp-part:0')
    await expect.poll(async () => (await markState(g)).tag).toMatch(/^[A-Z0-9]{4}$/)
    expect((await markState(g)).visible).not.toBe(full.code)
    await g.tap('stamp-part:0')
    await expect.poll(() => markState(g)).toEqual(full)
    await closeMark(g)
  }
  await g.tap('back')
  await g.reaches('home')
  g.clean()
})

async function portable(g: Game, info: TestInfo, fromClock=false) {
  const page = g.page
  if(fromClock){
    await g.tap('menu')
    await g.tap('tab:0')
  } else await g.tap('table')
  await g.tap('scene:2')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(12)
  const lever = await g.spot('lever')
  await page.touchscreen.tap(lever.x + lever.w * 0.45, lever.y + lever.h * 0.5)
  await expect.poll(async () => (await g.peek()).lever).toBe(0)
  const frozen = await g.peek()
  expect(frozen.scene).toBe('eight')
  await g.tap('back')
  await g.reaches('home')
  await review(g)
  await expect.poll(() => g.peek()).toMatchObject({ preview: false, tick: frozen.tick, bodies: 3, hash: frozen.hash })
  const sentMark = await seeMark(g, 'postmark-sent', false)
  await closeMark(g)
  const download = page.waitForEvent('download')
  await g.tap('pack')
  const file = await download
  expect(file.suggestedFilename()).toBe('infinity-journey.infinity')
  const path = info.outputPath('journey.infinity')
  await file.saveAs(path)
  await g.tap('back')
  await g.reaches('home')
  return { path, frozen, sentMark }
}

test('完整旅程下载、选择文件、预览、重开与切回本机', async ({ page }, info) => {
  test.slow()
  await page.setViewportSize({ width: 320, height: 568 })
  const g = await new Game(page, info).open()
  const { path, frozen, sentMark } = await portable(g, info)
  await g.tap('table')
  await g.tap('menu')
  await g.tap('tab:0')
  await g.tap('scene:4')
  await expect.poll(async () => (await g.peek()).scene).toBe('feast')
  await g.tap('back')
  await g.reaches('home')
  await openFile(g, path)
  await expect.poll(() => g.peek()).toMatchObject({ preview: true, tick: frozen.tick, bodies: 3, hash: frozen.hash })
  await page.screenshot({ path: info.outputPath('preview.png') })
  const mark = await seeMark(g, 'postmark-compare', true)
  expect(mark.code).toBe(sentMark.code)
  expect(mark.changes).toBeGreaterThan(0)
  expect(mark.peer).not.toBe(mark.code)
  await g.tap('stamp-flip')
  await expect.poll(() => markState(g)).toMatchObject({ ...mark, flip: true, visible: mark.peer })
  // WebKit can still expose the previous composited canvas after the
  // game has accepted "看当前". Wait for fresh frames, then read exactly
  // once. The expectation below still decodes all 64 pixels from the image.
  const switched = await g.frames()
  await page.waitForFunction(before =>
    (window as Window & { infinity?: { frames:number } }).infinity!.frames >= before+3, switched)
  await g.capture('postmark-current', async image => { expect(await readGrid(g, image)).toBe(mark.peer) })
  await g.tap('stamp-part:0')
  await expect.poll(async () => (await markState(g)).tag).not.toBe('')
  const local = await markState(g)
  await g.tap('stamp-flip')
  await expect.poll(async () => (await markState(g)).visible).not.toBe(local.visible)
  expect((await markState(g)).tag).toBe(local.tag)
  await closeMark(g)
  await g.tap('back')
  await g.reaches('home')
  await g.tap('table')
  await expect.poll(async () => (await g.peek()).scene).toBe('feast')
  await g.tap('back')
  await g.reaches('home')
  await openFile(g, path)
  await g.tap('carry')
  await g.reaches('home')
  await page.waitForFunction(() => (window as unknown as { infinity: { store: { settled(): Promise<boolean> } } }).infinity.store.settled())
  await g.open()
  await g.tap('table')
  await g.reaches('sandbox')
  expect(await g.peek()).toMatchObject({ scene: 'eight', bodies: 3, hash: frozen.hash, tick: frozen.tick, lever: 0 })
  await g.tap('back')
  await g.reaches('home')
  await openFile(g, path)
  await g.tap('carry')
  await expect.poll(() => g.peek()).toMatchObject({ confirm: true })
  await page.screenshot({ path: info.outputPath('replace.png') })
  await g.tap('decline')
  await expect.poll(() => g.peek()).toMatchObject({ confirm: false })
  await g.tap('back')
  await g.reaches('home')
  await review(g)
  await page.screenshot({ path: info.outputPath('resume.png') })
  await g.tap('switch-journey')
  await g.reaches('home')
  await g.tap('table')
  await expect.poll(async () => (await g.peek()).scene).toBe('feast')
  await g.tap('back')
  await g.reaches('home')
  await review(g)
  await g.tap('switch-journey')
  await g.reaches('home')
  await g.tap('table')
  await expect.poll(() => g.peek()).toMatchObject({ scene: 'eight', hash: frozen.hash, tick: frozen.tick })
  g.clean()
})

test('沙盒里收到系统文件，退出预览仍在同一时刻，链接无权切换旅程', async ({ page }, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  const { path, frozen } = await portable(g, info)
  const data = await readFile(path)
  await g.tap('table')
  await g.reaches('sandbox')
  await g.spot('back')
  // Deliver the real downloaded bytes to the same host entry point as
  // an OS document request while a different screen has focus.
  await page.evaluate((b) => {
    const { game } = (window as unknown as { infinity: { game: { file(n: string, b: Uint8Array): void } } }).infinity
    game.file('infinity-journey.infinity', new Uint8Array(b))
  }, [...data])
  await g.reaches('journey')
  expect(await g.peek()).toMatchObject({ preview: true, tick: frozen.tick, hash: frozen.hash })
  await g.tap('back')
  await g.reaches('sandbox')
  expect(await g.peek()).toMatchObject({ scene: 'eight', tick: frozen.tick, hash: frozen.hash, lever: 0 })
  await g.tap('back')
  await g.reaches('home')
  await g.open('', '#w=' + data.toString('base64url'))
  await g.spot('inbox')
  expect(await g.screen()).toBe('home')
  const stored = await page.evaluate(() => {
    const { store } = (window as unknown as { infinity: { store: { get(k: string): Uint8Array | undefined } } }).infinity
    return Boolean(store.get('transfer_index') || store.get('transfer_base'))
  })
  expect(stored).toBe(false)
  g.clean()
})

const binary = process.env.INFINITY_DESKTOP
if (binary) {
  async function calibrate(g:Game, first:boolean) {
    if(first){
      await g.tap('table')
      await g.reaches('sandbox')
    } else {
      await g.tap('menu')
      await g.tap('tab:0')
    }
    await g.tap('scene:4')
    await expect.poll(()=>g.peek()).toMatchObject({scene:'feast'})
    await g.tap('photon-clock')
    await g.reaches('bezel')
    await g.tap('echo-room:2')
    await expect.poll(()=>g.peek()).toMatchObject({stage:2,book:first?0:1})
    const dial=[292,35,116]
    if(first){
      for(const [j,v] of dial.entries()) await tune(g,j,v)
      await expect.poll(()=>g.peek()).toMatchObject({dial,solved:true,judged:false})
      await g.tap('echo-fire')
    }
    await expect.poll(()=>g.peek(),{timeout:45000}).toMatchObject({
      stage:2,dial,book:1,solved:true,judged:first,running:false,rays:[true,true],probe:null,
    })
    const reading=await g.peek()
    await g.capture(first?'sent-clock':'returned-clock')
    await g.tap('echo-back')
    await g.reaches('sandbox')
    return reading
  }

  async function listen(g: Game, first: boolean) {
    await g.tap('rooms')
    await g.reaches('atlas')
    await g.tap('room:17')
    await g.tap('enter')
    await g.reaches('chamber')
    await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(4)
    await g.tap('ruler')
    await g.tap('ruler-knock')
    await g.tap('sonar')
    await g.reaches('sonar')
    await g.tap('ear-stage:2')
    if (first) {
      await expect.poll(()=>g.peek()).toMatchObject({book:0,mask:0,turn:false})
      await g.tap('ear-pick:6')
      await g.tap('ear-pick:7')
      await expect.poll(()=>g.peek()).toMatchObject({groups:36,unique:false})
      await g.tap('ear-change')
      await g.tap('ear-save')
    }
    await expect.poll(()=>g.peek()).toMatchObject({
      stage:2,turn:true,mask:192,book:1,unique:true,groups:81,marked:true,hunt:null,
      sites:[[0,0,1,-1],[0,0,1,1]],
      time:[[0,0,0,0,0,0,112,116],[0,0,0,0,0,0,89,116]],
    })
    const proof=await g.peek()
    await g.capture(first?'sent-array':'returned-array')
    // A saved layout is enough to reproduce the unsolved counterexample.
    await g.tap('ear-change')
    await expect.poll(()=>g.peek()).toMatchObject({
      turn:false,groups:36,twins:45,sites:proof.sites,time:Array(2).fill([0,0,0,0,0,0,92,116]),
    })
    await g.tap('ear-back')
    await g.reaches('chamber')
    await g.page.goto('about:blank')
    await g.open()
    return proof
  }

  async function solveBalance(g: Game, depart: boolean) {
    await g.tap('braid')
    await g.reaches('braid')
    await g.tap('dark-star')
    await g.reaches('dark-star')
    if(depart){
      await g.tap('dark-stage:2')
      await expect.poll(()=>g.peek()).toMatchObject({stage:2,x:0,z:0,stars:0})
      const a=await g.spot('dark-grid')
      const x=a.x+a.w/2, y=a.y+a.h/2
      await g.drag([x,y],[x-a.w*.4/2.16,y-a.h*.8/2.16],180)
      await expect.poll(()=>g.peek()).toMatchObject({x:-2,z:4,state:'Ambiguous',stars:0})
      await g.tap('dark-aim:2')
      await g.tap('dark-push:1')
      await expect.poll(()=>g.peek()).toMatchObject({instrument:7,mirrorPixels:43,state:'OtherSide'})
      await g.tap('dark-flip')
    }
    await expect.poll(()=>g.peek()).toMatchObject({
      stage:2,aim:2,x:-2,z:4,mass:2,side:-1,instrument:7,state:'Resolved',day:60,stars:1,
      pixels:0,passive:0,mirrorPixels:43,signal:[5,2,1,990,990,947],
    })
    const state=await g.peek()
    // The lock flash and orbit reveal both end before the board is compared.
    await g.settle(0.8)
    await g.capture(depart?'sent-balance':'returned-balance')
    await g.tap('dark-back')
    await g.reaches('braid')
    await g.tap('seam-back')
    await g.reaches('home')
    return state
  }

  async function thirdRoom(g: Game) {
    await g.tap('braid')
    await g.reaches('braid')
    await g.tap('sling')
    await g.reaches('sling')
    await g.tap('shot-room:2')
    await expect.poll(() => g.peek()).toMatchObject({ room: 2 })
  }
  async function leaveRoom(g: Game) {
    await g.tap('shot-back')
    await g.reaches('braid')
    await g.tap('seam-back')
    await g.reaches('home')
  }

  // Keep two distinct records. The solved puzzle is not the active table.
  // At this timestamp the blue ball has landed but gold has yet to enter.
  async function carriedRift(g: Game, send: boolean) {
    type Frame = { t:number, times:number[], points:[number,number][] }
    const frame = async()=>await g.peek() as unknown as Frame
    const step = async(i:number)=>{
      const t=(await frame()).times[i]
      expect(t).toBeGreaterThan(0)
      await g.tap('rift-next')
      await expect.poll(()=>g.peek()).toMatchObject({t,running:false})
    }
    await g.tap('rooms')
    await g.reaches('atlas')
    await g.tap('returning')
    await g.reaches('returning')
    if (send) {
      await g.tap('rift-task:2')
      await g.tap('rift-level:0')
      await g.tap('rift-delay:0')
      await g.tap('rift-path:1')
      await expect.poll(()=>g.peek()).toMatchObject({task:2,setting:[21,55],target:0})
      for(const i of [0,1,3,2])await step(i)
      await g.tap('rift-mark')
      await expect.poll(()=>g.peek()).toMatchObject({done:true,seals:1,record:[21,55]})
      await g.tap('rift-task:6')
      await g.tap('rift-path:1')
      for(const i of [0,1,3])await step(i)
    }
    await expect.poll(()=>g.peek()).toMatchObject({
      task:6,setting:[27,70],rank:1,seals:1,alive:[true,true],running:false,guide:false
    })
    const state=await frame()
    expect(state.t).toBe(state.times[3])
    expect(state.times[2]-state.t).toBeCloseTo(3.305,3)
    expect(Math.hypot(...state.points[1])).toBeCloseTo(15,10)
    await g.capture((send?'sent':'returned')+'-rift')
    if(!send) {
      await step(2)
      await expect.poll(()=>g.peek()).toMatchObject({alive:[true,false]})
      await g.tap('rift-task:2')
      await g.tap('rift-recall')
      await expect.poll(()=>g.peek()).toMatchObject({
        task:2,setting:[21,55],seen:1,done:true,seals:1,record:[21,55]
      })
    }
    await g.tap('rift-back')
    await g.reaches('atlas')
    await g.tap('back')
    await g.reaches('home')
    return state
  }
  // Keep a photograph from the puzzle, then send a different exposure
  // using the burn from the live port. The recipient must restore both.
  async function carriedLens(g: Game, send: boolean) {
    const lock = async () => {
      await g.tap('lens-table')
      await expect.poll(() => g.peek()).toMatchObject({table:true})
      await g.tap('lens-echo:7')
      await expect.poll(() => g.peek()).toMatchObject({focus:1, running:false})
    }
    const film = { task:4, source:[1,5,8], burn:[86,1], ready:true, score:3,
      lit:[[0,3],[2,0],[1,1]], focus:1 }
    const lamp = { task:5, source:[2,8,1], guest:[86,1], burn:[86,1], album:1 }
    await g.tap('braid')
    await g.reaches('braid')
    await g.tap('caustic')
    await g.reaches('caustic')
    if (send) {
      await g.tap('lens-task:4')
      await g.tap('lens-x:0')
      await g.tap('lens-y:1')
      await expect.poll(()=>g.peek()).toMatchObject({source:film.source, guest:[86,1]})
      await lock()
      await expect.poll(()=>g.peek()).toMatchObject(film)
      await g.tap('lens-shoot')
      await expect.poll(()=>g.peek()).toMatchObject({album:1, record:film.source})
      await g.tap('lens-task:5')
      await g.tap('lens-guest')
      await expect.poll(()=>g.peek()).toMatchObject(lamp)
      await lock()
      await g.tap('lens-back')
    }
    await expect.poll(()=>g.peek()).toMatchObject({...lamp,focus:1,table:false,ready:false})
    const state = await g.peek()
    const events = state.events as unknown as number[][]
    expect(events).toHaveLength(15)
    expect(state.t).toBe(events.find(([i,j])=>i===1 && j===1)?.[2])
    await g.capture((send?'sent':'returned')+'-lens')
    if (!send) {
      await g.tap('lens-task:4')
      await g.tap('lens-recall')
      await expect.poll(()=>g.peek()).toMatchObject({...film,record:film.source})
      expect(Number((await g.peek()).t)).toBeCloseTo(2.1836778629292,10)
      await g.capture('returned-lens-album')
    }
    await g.tap('lens-back')
    await g.reaches('braid')
    await g.tap('seam-back')
    await g.reaches('home')
    return state
  }
  async function carriedBurn(g: Game, send:boolean) {
    await g.tap('braid')
    await g.reaches('braid')
    await g.tap('narrows')
    await g.reaches('narrows')
    if (send) {
      await g.tap('burn-trip:2')
      await g.tap('burn-pin')
      await g.tap('burn-angle:0')
      for(let i=0;i<3;i++)await g.tap('burn-event')
      await expect.poll(()=>g.peek()).toMatchObject({solved:true,stamps:1})
      await g.tap('burn-axes')
      await g.tap('burn-zero')
      await g.tap('burn-event')
    }
    await expect.poll(()=>g.peek()).toMatchObject({
      mission:2,speed:86,angle:5,frame:true,solved:false,stamps:1,
      best:[86,5],pinned:[86,10],parallel:true,running:false
    })
    const state=await g.peek()
    await g.capture((send?'sent':'returned')+'-flight')
    if(!send) {
      await g.tap('burn-event')
      await g.tap('burn-event')
      await expect.poll(()=>g.peek()).toMatchObject({solved:true,stamps:1,t:state.target})
    }
    await g.tap('burn-back')
    await g.reaches('braid')
    await g.tap('seam-back')
    await g.reaches('home')
    return state
  }
  async function carriedMail(g: Game, send: boolean) {
    const source = [1, 3, 4, 16, 21, 0]
    const answer = [21, 9, 8, 22, 1, 0]
    await g.tap('armillary')
    await g.reaches('armillary')
    await g.tap('orbit-mode:3')
    if (send) {
      await g.tap('post-example')
      await g.tap('post-test')
      for (const port of answer) await g.tap('port:' + port)
      await expect.poll(() => g.peek()).toMatchObject({ solved: true, power: [1, 0] })
      await g.tap('orbit-undo')
    }
    await expect.poll(() => g.peek()).toMatchObject({
      mail: true, guest: false, test: true, lost: 3, source, count: 5,
      steps: answer.slice(0, 5), kept: true, solved: false,
    })
    const state=await g.peek()
    if (!send) {
      await g.tap('orbit-recall')
      await expect.poll(() => g.peek()).toMatchObject({
        steps: answer, spin: [0, -24, -6, -48], power: [1, 0], solved: true,
      })
      await g.capture('restored-letter')
    }
    await g.tap('orbit-back')
    await g.reaches('home')
    return state
  }

  async function carriedLight(g: Game, send: boolean) {
    await g.tap('armillary')
    await g.reaches('armillary')
    await g.tap('orbit-mode:2')
    await expect.poll(() => g.peek()).toMatchObject({ light: true })
    const reference = [1, 2, 4, 16, 21, 0]
    const twin = [1, 15, 6, 8, 10, 0]
    if (send) {
      await g.tap('beam-stage:2')
      for (const i of twin) await g.tap('port:' + i)
      await expect.poll(() => g.peek()).toMatchObject({ met: true, marks: 1 })
      await g.tap('orbit-undo')
      await g.tap('beam-stage:4')
      for (const i of reference) await g.tap('port:' + i)
      await g.tap('beam-keep')
      await expect.poll(() => g.peek()).toMatchObject({ count: 0, arm: reference })
      for (const i of twin) await g.tap('port:' + i)
    }
    await expect.poll(() => g.peek()).toMatchObject({
      test: 4, arm: reference, steps: twin, reference: [18, -36, 0, -36], spin: [-18, 36, 0, 36],
      power: [0, 1], phase: 0, marks: 1, kept: [false, false, true, false],
    })
    const state = await g.peek()
    if (!send) {
      await g.tap('beam-stage:2')
      await expect.poll(() => g.peek()).toMatchObject({ count: 5, met: false })
      await g.tap('orbit-recall')
      await expect.poll(() => g.peek()).toMatchObject({ steps: twin, met: true, power: [0, 1] })
    }
    await g.tap('orbit-back')
    await g.reaches('home')
    return state
  }

  async function transported(g: Game, send: boolean) {
    await g.tap('armillary')
    await g.reaches('armillary')
    await g.tap('orbit-mode:1')
    await expect.poll(() => g.peek()).toMatchObject({loop: true})
    if (send) {
      await g.tap('loop-stage:2')
      await expect.poll(() => g.peek()).toMatchObject({test: 2, count: 0})
      for (const i of [1, 2, 0, 12, 14, 0]) await g.tap('port:' + i)
      await expect.poll(() => g.peek()).toMatchObject({met: true, marks: 1})
      await g.tap('orbit-swap')
    }
    // Keep the successful witness AND the current, differently ordered attempt.
    await expect.poll(() => g.peek()).toMatchObject({
      test: 2, steps: [12, 14, 0, 1, 2, 0], raw: [-521, 521, -600, -400],
      met: false, marks: 1, kept: [false, false, true, false], error: 15.76872569,
    })
    const state = await g.peek()
    if (!send) {
      await g.tap('orbit-undo')
      await g.tap('orbit-recall')
      await expect.poll(() => g.peek()).toMatchObject({met: true, raw: [-521, 521, -400, -600]})
    }
    await g.tap('orbit-back')
    await g.reaches('home')
    return state
  }

  test('网页行囊在 Linux 修改图纸后回到手机浏览器 @travel', async ({ browser, page }, info) => {
    // Entire tour on a software WebGL runner, including a second profile.
    // Keep individual interaction and native process limits independent.
    test.setTimeout(600_000)
    const origin = await new Game(page, info).open()
    const sentArray=await listen(origin,true)
    const sentTape=await calibratedCoast(origin,true)
    const sentStar=await starPrint(origin,true)
    const sentRift=await carriedRift(origin,true)
    const sentBurn=await carriedBurn(origin,true)
    const sentLens=await carriedLens(origin,true)
    const sentMail=await carriedMail(origin,true)
    const sentSpin=await carriedLight(origin,true)
    const sentLoop=await transported(origin,true)
    const sentBalance=await solveBalance(origin,true)
    await thirdRoom(origin)
    const r = await origin.spot('shot-map')
    await page.touchscreen.tap(r.x + r.w * 21.5 / 41, r.y + r.h * 5.5 / 41)
    const solution = { room: 2, aim: [21, 35], mask: 3, neighbours: [true, true, true, true], solved: true }
    await expect.poll(() => origin.peek()).toMatchObject({ ...solution, marked: false, done: 0 })
    const key = await origin.spot('shot-fire')
    const finger = await page.context().newCDPSession(page)
    await finger.send('Input.dispatchTouchEvent', {
      type: 'touchStart', touchPoints: [{ id: 1, x: key.x + key.w / 2, y: key.y + key.h / 2 }],
    })
    try {
      await origin.settle(0.54)
    } finally {
      await finger.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
      await finger.detach()
    }
    const cloud = { ...solution, rain: true, flying: false, delivered: false, ready: 81, pairs: 81, counts: [81, 81, 81] }
    await expect.poll(() => origin.peek()).toMatchObject({ ...cloud, done: 0, marked: false })
    const webRain = await origin.peek()
    await origin.capture('travel-rain')
    await origin.tap('shot-fire')
    await expect.poll(() => origin.peek(), { timeout: 30_000 }).toMatchObject({ delivered: true, marked: true, done: 1 })
    const shot = await origin.peek()
    await leaveRoom(origin)
    const sentClock=await calibrate(origin,true)
    const { path, frozen, sentMark } = await portable(origin, info, true)
    // After the download survives the sender's exit, the native window
    // and the clean receiver can use the full software renderer budget.
    await page.close()
    origin.clean()
    const output = info.outputPath('native')
    const script = ['-a', '-s', '-screen 0 1280x800x24', 'python3', '../../tools/travel_check.py', binary, path, output]
    await promisify(execFile)('xvfb-run', script, { timeout: 190_000 })
    const record = JSON.parse(await readFile(join(output, 'travel.json'), 'utf8'))
    const expected = { tick: frozen.tick, hash: frozen.hash, bodies: 3 }
    const transfer = { ...expected, bows: 1, rays: 1, ears: 1, tapes: 1, duets: 1, rings: 1, spins: 1, letter: 2, flights: 1, rifts: 1, lenses: 1, dark: 1, depth: 48, second: 54 }
    expect(record.nativeRain).toMatchObject({ ...cloud, done: 1, marked: true })
    expect(record.nativeRain.duration).toBeCloseTo(Number(webRain.duration), 7)
    expect(record.imported).toMatchObject({ ...transfer, drafts: 0, preview: true })
    expect(record.exported).toMatchObject({ ...transfer, drafts: 1, preview: false })
    expect(sentMark).toMatchObject({ items: 14, level: 23 })
    expect(record.nativeIn).toMatchObject({ code: sentMark.code, items: 14, level: 23 })
    expect(record.nativeOut.code).not.toBe(sentMark.code)
    // An empty profile cannot fall back to the local firing record.
    const destination = await browser.newContext({
      ...devices['Pixel 7'], deviceScaleFactor: 1, baseURL: info.project.use.baseURL,
    })
    const g = await new Game(await destination.newPage(), info).open()
    await review(g)
    const empty = await g.peek()
    expect(empty).toMatchObject({ preview: false, bows: 0, rays: 0, ears: 0, tapes: 0, duets: 0, rings: -1, spins: -1, letter: -1, flights: -1, rifts: -1, lenses: -1, dark: -1, depth: -1, second: -1, bodies: 0, drafts: 0 })
    await g.tap('back')
    await g.reaches('home')
    await openFile(g, join(output, 'infinity-journey.infinity'))
    const preview = await g.peek()
    expect(preview).toMatchObject({ ...transfer, drafts: 1, preview: true })
    const previewMark = await seeMark(g, 'postmark-preview', true)
    expect(previewMark).toMatchObject({code: record.nativeOut.code, items: 16, pages: 4, level: 23})
    await g.fits(['stamp-back', 'stamp-flip', 'stamp-prev', 'stamp-next',
      'stamp-part:0', 'stamp-part:1', 'stamp-part:2', 'stamp-part:3'])
    await g.tap('stamp-part:0')
    await expect.poll(async () => (await markState(g)).tag).not.toBe('')
    await g.tap('stamp-prev')
    await expect.poll(() => markState(g)).toMatchObject({ page: 3, tag: '', visible: previewMark.code })
    await g.capture('postmark-last-page')
    await g.tap('stamp-next')
    await expect.poll(() => markState(g)).toEqual(previewMark)
    await closeMark(g)
    await g.fits(['list-prev','list-next','carry','postmark'])
    await expect.poll(async()=>Number((await g.peek()).pages)).toBeGreaterThan(1)
    await g.tap('list-next')
    await expect.poll(()=>g.peek()).toMatchObject({page:1,preview:true,flights:1,rifts:1,lenses:1})
    await g.capture('journey-second-page')
    await g.tap('list-prev')
    await expect.poll(()=>g.peek()).toMatchObject({page:0,preview:true,flights:1,rifts:1,lenses:1})
    await g.tap('carry')
    await g.reaches('home')
    // Nothing has been edited on the destination. Re-export and compare
    // every chunk, allowing only elapsed time and its derived checksums.
    await review(g)
    const returnedMark = await seeMark(g, 'postmark-returned', false)
    expect(returnedMark).toEqual(record.nativeOut)
    await closeMark(g)
    const download = g.page.waitForEvent('download')
    await g.tap('pack')
    const again = info.outputPath('reexport.infinity')
    await (await download).saveAs(again)
    const original = join(output, 'infinity-journey.infinity')
    const checker = process.env.INFINITY_JOURNEY_CHECK || join(dirname(binary), 'examples', 'journey_check')
    const { stdout } = await promisify(execFile)(checker, [original, again], { timeout: 30_000 })
    const proof = JSON.parse(stdout)
    const describe = async (file: string) => {
      const bytes = await readFile(file)
      return { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }
    }
    expect(proof.pass).toBe(23)
    expect(proof.chunks).toBe(17)
    expect(proof.played[1]).toBeGreaterThanOrEqual(proof.played[0])
    await writeFile(info.outputPath('reexport.json'), JSON.stringify({
      ...proof, before: await describe(original), after: await describe(again),
    }, null, 2))
    await g.tap('back')
    await g.reaches('home')
    const returnedArray=await listen(g,false)
    expect(returnedArray).toEqual(sentArray)
    const returnedTape=await calibratedCoast(g,false)
    expect(returnedTape).toEqual(sentTape)
    const returnedStar=await starPrint(g,false)
    expect(returnedStar).toEqual(sentStar)
    const returnedRift=await carriedRift(g,false)
    expect(returnedRift).toEqual(sentRift)
    const returnedBurn=await carriedBurn(g,false)
    expect(returnedBurn).toEqual(sentBurn)
    const returnedLens=await carriedLens(g,false)
    expect(returnedLens).toEqual(sentLens)
    const returnedMail=await carriedMail(g,false)
    expect(returnedMail).toEqual(sentMail)
    const returnedSpin=await carriedLight(g,false)
    expect(returnedSpin).toEqual(sentSpin)
    const returnedLoop=await transported(g,false)
    expect(returnedLoop).toEqual(sentLoop)
    const returnedBalance=await solveBalance(g,false)
    expect(returnedBalance).toEqual(sentBalance)
    await thirdRoom(g)
    const returned = await g.peek()
    expect(returned).toMatchObject({ ...solution, marked: true, done: 1, delivered: false, clock: 0 })
    await g.capture('returned-sling')
    await leaveRoom(g)
    await g.tap('studio')
    await g.reaches('studio')
    const drawing = await g.peek()
    expect(drawing).toMatchObject({ echo: true, slot: 1 })
    await g.capture('returned-drawing')
    await g.tap('back')
    await g.reaches('home')
    await g.tap('table')
    await g.reaches('sandbox')
    const reopened = await g.peek()
    expect(reopened).toMatchObject({ ...expected, scene: 'eight', lever: 0 })
    await g.capture('returned-world')
    // Inspect the preserved three-body world before changing the scene on
    // this disposable receiver. An old browser could not supply the dial.
    const returnedClock=await calibrate(g,false)
    expect(returnedClock.clock).toBe(0)
    for(const k of ['dial','arrivals','lag','errors','seconds','solar'])
      expect(returnedClock[k]).toEqual(sentClock[k])
    g.clean()
    await destination.close()
    const evidence = { web: frozen, sentMark, previewMark, returnedMark, sentRift, returnedRift, sentBurn, returnedBurn, sentLens, returnedLens, sentMail, returnedMail, sentSpin, returnedSpin, sentLoop, returnedLoop, sentBalance, returnedBalance, ...record, empty, preview, drawing, reopened, webRain, shot, returned, sentClock, returnedClock, sentArray, returnedArray, sentTape, returnedTape, sentStar, returnedStar }
    await writeFile(info.outputPath('round-trip.json'), JSON.stringify(evidence, null, 2) + '\n')
  })
}
