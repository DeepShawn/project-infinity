import { expect, type Page, type TestInfo } from '@playwright/test'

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
    await this.page.waitForFunction(() => ((window as Hooks).infinity?.frames ?? 0) > 2, undefined, { timeout: 60_000 })
    return this
  }
  screen(): Promise<string> { return this.page.evaluate(() => (window as Hooks).infinity!.game.screen()) }
  async peek(): Promise<Record<string, number | string | boolean>> { return JSON.parse(await this.page.evaluate(() => (window as Hooks).infinity!.game.peek())) }
  async stats(): Promise<{ backend: string; width: number; height: number; time: number }> { return JSON.parse(await this.page.evaluate(() => (window as Hooks).infinity!.game.stats())) }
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
  async shades(): Promise<[number, number, number]> {
    // Without a Vulkan driver, headless Chromium leaves WebGPU canvases out of its screenshots.
    // There the engine reads back what it has drawn: this proves the picture, not its way to the
    // screen, which only a real device can prove.
    if (this.webgpu) return this.page.evaluate(async () => {
      const d = await (window as Hooks).infinity!.game.picture()
      const n: [number, number, number] = [0, 0, 0]
      for (let k = 0; k < d.length; k += 4) { const l = d[k]! + d[k + 1]! + d[k + 2]!; n[l < 90 ? 0 : l < 420 ? 1 : 2]! += 4 / d.length }
      return n
    })
    const png = (await this.page.screenshot()).toString('base64')
    return this.page.evaluate(async (b) => {
      const i = await createImageBitmap(new Blob([Uint8Array.from(atob(b), (c) => c.charCodeAt(0))]))
      const c = new OffscreenCanvas(96, 96).getContext('2d')!
      c.drawImage(i, 0, 0, 96, 96)
      const d = c.getImageData(0, 0, 96, 96).data
      const n: [number, number, number] = [0, 0, 0]
      for (let k = 0; k < d.length; k += 4) { const l = d[k]! + d[k + 1]! + d[k + 2]!; n[l < 90 ? 0 : l < 420 ? 1 : 2]! += 4 / d.length }
      return n
    }, png)
  }
  clean(): void { expect(this.errors).toEqual([]) }
}
