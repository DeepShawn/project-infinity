import { expect, type Page, type TestInfo } from '@playwright/test'
import { writeFile } from 'node:fs/promises'

type Hooks = { infinity?: { frames: number; voice: { state: string }; game: { picture(): Promise<Uint8Array>; screen(): string; peek(): string; stats(): string; spot(n: string): Float32Array | undefined; quality(q: number): void; hide(): void; show(): void } } }

/** Finds and touches things in a game that is one big canvas. */
export class Game {
  readonly errors: string[] = []
  constructor(readonly page: Page, private readonly info: TestInfo) {
    page.on('pageerror', (e) => this.errors.push(e.message))
    page.on('console', (m) => { if (m.type() === 'error') this.errors.push(m.text()) })
    page.on('request', (r) => { if (!/^(http:\/\/localhost|data:|blob:)/.test(r.url())) this.errors.push(`外部请求 ${r.url()}`) })
  }
  get webgpu(): boolean { return this.info.project.name.includes('webgpu') }
  async open(query = '', hash = ''): Promise<this> {
    await this.page.goto(`./?gpu=${this.webgpu ? 'webgpu' : 'webgl'}&tier=0${query}${hash}`)
    await this.ready()
    // A software fallback must never be counted as a passing GPU run.
    // Paper and staged recovery scenarios explicitly use page.goto().
    const { backend, gpu } = await this.stats()
    this.info.annotations.push({ type: 'renderer', description: `${backend} · ${gpu}` })
    if (!this.webgpu) expect(backend).toBe('Gl')
    return this
  }
  async ready(): Promise<void> {
    await this.page.waitForFunction(() => ((window as Hooks).infinity?.frames ?? 0) > 2, undefined, { timeout: 60_000 })
  }
  screen(): Promise<string> { return this.page.evaluate(() => (window as Hooks).infinity!.game.screen()) }
  async peek(): Promise<Record<string, number | string | boolean>> { return JSON.parse(await this.page.evaluate(() => (window as Hooks).infinity!.game.peek())) }
  async stats(): Promise<{ backend: string; gpu: string; width: number; height: number; time: number; submitted: number; transitioning: boolean }> { return JSON.parse(await this.page.evaluate(() => (window as Hooks).infinity!.game.stats())) }
  frames(): Promise<number> { return this.page.evaluate(() => (window as Hooks).infinity!.frames) }
  /** Where a control is, once it has come to rest: many of them glide into place. */
  async spot(name: string): Promise<{ x: number; y: number; w: number; h: number }> {
    const h = await this.page.waitForFunction((n) => {
      const w = window as Hooks & { rest?: [string, number] }
      const s = w.infinity!.game.spot(n)
      const now = `${n} ${s ? [...s].map(Math.round).join(' ') : ''}`
      // The game's own time: on a slow device many frames pass in which nothing has moved yet.
      const time = (JSON.parse(w.infinity!.game.stats()) as { time: number }).time
      if (s && w.rest?.[0] === now && time > w.rest[1] + 0.09) return [...s]
      if (w.rest?.[0] !== now) w.rest = [now, time]
      return null
    }, name, { timeout: 60_000 }).catch(async (error: unknown) => {
      const where = await this.screen().catch(() => 'unavailable')
      const state = await this.peek().catch(() => ({}))
      throw new Error(`找不到控件 ${name}，当前画面 ${where} ${JSON.stringify(state)}`, { cause: error })
    })
    const [x, y, w, k] = (await h.jsonValue()) as number[]
    return { x: x!, y: y!, w: w!, h: k! }
  }
  async tap(name: string): Promise<void> {
    const s = await this.spot(name)
    const at = [s.x + s.w / 2, s.y + s.h / 2] as const
    if (this.info.project.name === 'desktop') await this.page.mouse.click(...at)
    else await this.page.touchscreen.tap(...at)
  }
  /** A new screen starts behind a fade. Wait on simulation time, including
   * when a low FPS browser has capped the duration of each tick. */
  async settle(seconds = 0.7) {
    const start = (await this.stats()).time
    await expect.poll(async () => (await this.stats()).time, {timeout:45_000}).toBeGreaterThan(start + seconds)
  }
  async reaches(screen: string): Promise<void> { await expect.poll(() => this.screen(), { timeout: 30_000 }).toBe(screen) }
  /** Moves one finger, in steps, and leaves it down for a while. */
  async drag(from: [number, number], to: [number, number], hold = 0): Promise<void> {
    const c = await this.page.context().newCDPSession(this.page)
    const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', p?: [number, number]) => c.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1], id: 1 }] : [] })
    await send('touchStart', from)
    for (let i = 1; i <= 6; i++) { await send('touchMove', [from[0] + ((to[0] - from[0]) * i) / 6, from[1] + ((to[1] - from[1]) * i) / 6]); await this.page.waitForTimeout(30) }
    await this.page.waitForTimeout(hold)
    await send('touchEnd')
  }
  /** Two fingers move apart (or together) along a slanted line through a point. */
  async spread(at: [number, number], from: number, to: number, hold = 0): Promise<void> {
    const c = await this.page.context().newCDPSession(this.page)
    const both = (r: number) => [{ x: at[0] - r * 0.6, y: at[1] - r * 0.8, id: 1 }, { x: at[0] + r * 0.6, y: at[1] + r * 0.8, id: 2 }]
    await c.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: both(from) })
    for (let i = 1; i <= 10; i++) { await c.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: both(from + ((to - from) * i) / 10) }); await this.page.waitForTimeout(40) }
    await this.page.waitForTimeout(hold)
    await c.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  }
  /** Shares of dark, middling and bright pixels: an empty or broken picture has only one kind. */
  async shades(surface?: Buffer): Promise<[number, number, number]> {
    // Without a Vulkan driver, headless Chromium leaves WebGPU canvases out of its screenshots.
    // There the engine reads back what it has drawn: this proves the picture, not its way to the
    // screen, which only a real device can prove.
    if (this.webgpu && !surface) return this.page.evaluate(async () => {
      const d = await (window as Hooks).infinity!.game.picture()
      const n: [number, number, number] = [0, 0, 0]
      for (let k = 0; k < d.length; k += 4) { const l = d[k]! + d[k + 1]! + d[k + 2]!; n[l < 90 ? 0 : l < 420 ? 1 : 2]! += 4 / d.length }
      return n
    })
    const png = (surface ?? await this.page.screenshot()).toString('base64')
    return this.page.evaluate(async ({b, full}) => {
      const i = await createImageBitmap(new Blob([Uint8Array.from(atob(b), (c) => c.charCodeAt(0))]))
      // Sample original pixels: reducing thin strokes to 96 px can erase all highlights.
      const w=full ? i.width : 96, h=full ? i.height : 96
      const c = new OffscreenCanvas(w, h).getContext('2d')!
      c.drawImage(i, 0, 0, w, h)
      const d = c.getImageData(0, 0, w, h).data
      const n: [number, number, number] = [0, 0, 0]
      for (let k = 0; k < d.length; k += 4) { const l = d[k]! + d[k + 1]! + d[k + 2]!; n[l < 90 ? 0 : l < 420 ? 1 : 2]! += 4 / d.length }
      return n
    }, {b:png,full:!!surface})
  }
  /** Keep the browser capture and WebGPU texture readback separate. On a
   * software adapter Chromium can omit the GPU surface from the former. */
  async capture(name: string, verify?: (image: Buffer) => Promise<void>) {
    // A newly interactive screen can still be covered by the outgoing
    // frame. Wait only while the engine reports a transition.
    if ((await this.stats()).transitioning) {
      await this.page.waitForFunction(() => JSON.parse((window as Hooks).infinity!.game.stats()).transitioning === false)
    }
    const surface = await this.page.screenshot({path:this.info.outputPath(name + '.png')})
    if (!this.webgpu) {
      if (verify) await verify(surface)
      return
    }
    expect((await this.stats()).backend).toBe('BrowserWebGpu')
    const image=await this.page.evaluate(async () => {
      const view=document.querySelector<HTMLCanvasElement>('canvas#view')!
      const {width,height}=view
      const rgba=await (window as Hooks).infinity!.game.picture()
      if (rgba.length!==width*height*4) throw new Error('WebGPU 读回尺寸与画布不符')
      let mid=0,lit=0
      for(let k=0;k<rgba.length;k+=4){
        const l=rgba[k]!+rgba[k+1]!+rgba[k+2]!
        if(l>=420)lit++
        else if(l>=90)mid++
      }
      const copy=document.createElement('canvas')
      copy.width=width
      copy.height=height
      copy.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba),width,height),0,0)
      return {mid,lit,data:copy.toDataURL().split(',')[1]!}
    })
    const readback = Buffer.from(image.data, 'base64')
    await writeFile(this.info.outputPath(name+'.webgpu.png'), readback)
    if (verify) await verify(readback)
    expect(image.mid).toBeGreaterThan(100)
    expect(image.lit).toBeGreaterThan(30)
    const [, mid, lit] = await this.shades(surface)
    expect(mid).toBeGreaterThan(0.003)
    expect(lit).toBeGreaterThan(0.0001)
  }
  async fits(fields: string[]) {
    const v = this.page.viewportSize()!
    const previous: { name: string, x: number,y: number,w: number,h: number }[] = []
    // Compare targets from the same frame. Sequential spot() calls can
    // compare a target before a slide with a neighbour after that slide.
    const rects = await this.page.waitForFunction(names => {
      const engine = (window as Hooks).infinity!.game
      const now = names.map(name => {
        const r = engine.spot(name)
        return r && { name, x:r[0]!, y:r[1]!, w:r[2]!, h:r[3]! }
      })
      const host = window as Hooks & { layoutCheck?: [string, number] }
      if (!now.every(r => r !== undefined)) { delete host.layoutCheck; return null }
      const signature = JSON.stringify(now, (_, v: unknown) => typeof v === 'number' ? Math.round(v) : v)
      const time = (JSON.parse(engine.stats()) as { time: number }).time
      if (host.layoutCheck?.[0] !== signature) host.layoutCheck = [signature,time]
      if (time <= host.layoutCheck[1] + 0.09) return null
      delete host.layoutCheck
      return now
    }, fields, { timeout: 60_000 }).catch(async (error: unknown) => {
      const missing = await this.page.evaluate(names =>
        names.filter(key => !(window as Hooks).infinity?.game.spot(key)), fields).catch(() => fields)
      throw new Error('控件未同时就绪 ' + (missing.length ? missing : fields).join('、'), { cause: error })
    })
    const packed = await rects.jsonValue()
    await rects.dispose()
    if (!packed) throw new Error('画面控件未稳定')
    expect(packed).toHaveLength(fields.length)
    for (const r of packed) {
      const { name } = r
      expect(r.x, name).toBeGreaterThanOrEqual(-1)
      expect(r.y, name).toBeGreaterThanOrEqual(-1)
      expect(r.x+r.w, name).toBeLessThanOrEqual(v.width+1)
      expect(r.y+r.h, name).toBeLessThanOrEqual(v.height+1)
      expect(r.h, name).toBeGreaterThanOrEqual(32)
      for (const b of previous) {
        const dx = Math.min(r.x+r.w, b.x+b.w)-Math.max(r.x,b.x)
        const dy = Math.min(r.y+r.h, b.y+b.h)-Math.max(r.y,b.y)
        expect(Math.min(dx,dy),name+' / '+b.name).toBeLessThan(1)
      }
      previous.push(r)
    }
    return previous
  }
  clean(): void { expect(this.errors).toEqual([]) }
}
