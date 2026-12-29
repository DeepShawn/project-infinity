/** The services of the page, as the engine expects them (see `Page` in rust/src/lib.rs). */
import { work, type Game } from './wasm/infinity.js'
import { Documents } from './documents'
import { MotionPort } from './motion'
import type { Sound } from './sound'
import type { Store } from './store'
import { Installer, type Edition } from './install'

const CODE = /[#&]w=([A-Za-z0-9_-]+)/

export class Page {
  game: Game | undefined
  private worker: Worker | undefined
  workerBytes = 0
  // Keep the small instructions, never a second copy of the generated mesh.
  // A tab may lose its worker with a whole planet of requests still in flight.
  private readonly pending = new Map<number, Uint8Array>()
  private watchdog?: number
  private ready = false
  private readonly documents = new Documents()

  readonly installer: Installer
  edition(): Edition { return this.installer.view }
  updatePending(): boolean { return !!this.installer.view.candidate }
  install(action: string): void { this.installer.act(action) }

  constructor(private readonly store: Store, private readonly voice: Sound, module: WebAssembly.Module, build: string) {
    this.installer = new Installer(build, async () => {
      if (this.game?.screen() !== 'offline') return false
      this.game.hide()
      return await this.store.settled() && this.game.screen() === 'offline'
    }, () => { if (!document.hidden) this.game?.show() })
    try {
      const w = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module', name: 'infinity' })
      this.worker = w
      w.onmessage = ({ data }: MessageEvent<{ ready?: true; id: number; out: Uint8Array; bytes: number }>) => {
        if (this.worker !== w) return
        if (Number.isSafeInteger(data.bytes) && data.bytes >= 0) this.workerBytes = data.bytes
        if (data.ready) this.ready = true
        else if (this.pending.delete(data.id)) {
          this.watch()
          this.game?.done(data.id, data.out)
        }
      }
      w.onerror = (e) => { e.preventDefault(); this.retire(e.message) }
      w.onmessageerror = () => this.retire('后台结果无法读取')
      w.postMessage({ module })
    } catch (e) { this.retire(e) }
  }
  load(key: string): Uint8Array | undefined { return this.store.get(key) }
  save(key: string, data?: Uint8Array): void { this.store.set(key, data) }
  sound(data: Uint8Array, lasting: boolean): void { this.voice.send(data, lasting) }
  buzz(ms: number): void { try { navigator.vibrate?.(ms) } catch { /* not allowed here */ } }
  copy(text: string): boolean {
    const manual = () => this.dialog('请长按或选中后复制', text, true)
    try {
      if (navigator.clipboard?.writeText) void navigator.clipboard.writeText(text).catch(manual)
      else manual()
    } catch { manual() }
    return true
  }
  share(title: string, text: string): boolean {
    const url = CODE.test(text) ? text : undefined
    if (!navigator.share) return this.copy(text)
    void navigator.share(url ? { title, url } : { title, text }).catch((e: unknown) => { if ((e as Error).name !== 'AbortError') this.copy(text) })
    return true
  }
  link(code: string): string { return `${location.origin}${location.pathname}#w=${code}` }
  /** The code in the address, if someone was sent here with one. */
  static code(): string | undefined { return CODE.exec(location.hash)?.[1] }

  ask(title: string, text: string, long: boolean): void {
    this.dialog(title, text, long, (answer) => this.game?.text(answer))
  }
  private dialog(title: string, text: string, long: boolean, reply?: (value?: string) => void): void {
    const d = document.createElement('dialog')
    const h = document.createElement('h2')
    h.textContent = title
    const t = document.createElement(long ? 'textarea' : 'input')
    t.value = text
    t.readOnly = !reply
    t.setAttribute('aria-label', title)
    t.autocomplete = 'off'
    t.spellcheck = false
    const row = document.createElement('div')
    let done = false
    const end = (answer?: string) => { if (done) return; done = true; d.close(); d.remove(); reply?.(answer); document.getElementById('view')?.focus() }
    const buttons: [string, () => void][] = reply ? [['取消', () => end()], ['确定', () => end(t.value)]] : [['关闭', () => end()]]
    for (const [name, f] of buttons) {
      const b = document.createElement('button')
      b.textContent = name
      b.onclick = f
      row.append(b)
    }
    t.onkeydown = (e) => { e.stopPropagation(); if ((e as KeyboardEvent).key === 'Enter' && !long && !(e as KeyboardEvent).isComposing) end(t.value) }
    d.oncancel = () => end()
    d.append(h, t, row)
    document.body.append(d)
    d.showModal()
    t.focus()
    if (!long || !reply) t.select()
  }
  exports(name: string, data: Uint8Array): boolean {
    this.drop(name, new Blob([data.slice()], { type: 'application/octet-stream' }))
    return true
  }
  cancel_import(): void { this.documents.cancel() }
  imports(): void {
    if (!this.game) return
    const choose = this.documents.picker(this.game)
    const picker = document.createElement('input')
    picker.type = 'file'
    picker.onchange = () => {
      const f = picker.files?.[0]
      picker.value = ''
      if (f) void choose(f)
    }
    picker.click()
  }
  /** The picture of the frame that is being drawn is wanted. */
  photo(name: string): boolean {
    this.film.push((v) => {
      // Copied at once: a picture taken from the canvas itself may show a later frame.
      const c = document.createElement('canvas')
      c.width = v.width
      c.height = v.height
      c.getContext('2d', { willReadFrequently: true })?.drawImage(v, 0, 0)
      c.toBlob((b) => { if (b) this.keep(`${name}.png`, b) }, 'image/png')
    })
    return true
  }
  private readonly film: ((v: HTMLCanvasElement) => void)[] = []
  /** A canvas can be read only in the same task that has drawn it. */
  drawn(v: HTMLCanvasElement): void { for (const f of this.film.splice(0)) f(v) }
  private keep(name: string, b: Blob): void {
    const f = new File([b], name, { type: b.type })
    // Phones put it into the album from the sharing sheet, computers into the downloads.
    if (matchMedia('(pointer: coarse)').matches && navigator.canShare?.({ files: [f] })) { navigator.share({ files: [f] }).catch((e: unknown) => { if ((e as Error).name !== 'AbortError') this.drop(name, b) }); return }
    this.drop(name, b)
  }
  private drop(name: string, b: Blob): void {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(b)
    a.download = name
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 30_000)
  }
  private readonly motion = new MotionPort()
  wantMotion(interactive: boolean): void {
    void this.motion.listen(interactive, ok => this.game?.motion_permission(ok),
      v => this.game?.tilt(...v), v => this.game?.spin(...v))
  }
  endMotion(): void { this.motion.stop() }
  lab(): void { location.assign('./lab.html') }
  read?: (key: string) => void
  wiki(key: string): void { this.read?.(key) }
  fullscreen(): void {
    const e = document.documentElement
    if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined)
    else void e.requestFullscreen?.({ navigationUI: 'hide' }).catch(() => undefined)
  }
  clock(): number { return performance.now() / 1000 }
  private watch(): void {
    clearTimeout(this.watchdog)
    if (this.pending.size) this.watchdog = window.setTimeout(() => {
      if (document.hidden) this.watch()
      else this.retire('后台线程长时间没有响应')
    }, 45_000)
  }
  private retire(reason: unknown): void {
    console.warn('改由本机主线程计算', reason)
    clearTimeout(this.watchdog)
    this.worker?.terminate()
    this.worker = undefined
    this.workerBytes = 0
    this.ready = false
    // Do not call back into Wasm during submit. The caller is borrowing the game.
    const next = () => {
      const entry = this.pending.entries().next()
      if (entry.done) return
      const [id, task] = entry.value
      this.pending.delete(id)
      this.game?.done(id, work(task))
      if (this.pending.size) requestAnimationFrame(next)
    }
    if (this.pending.size) requestAnimationFrame(next)
  }
  submit(id: number, task: Uint8Array): boolean {
    if (!this.worker || !this.ready) return false
    try { this.worker.postMessage({ id, task }) } catch (e) {
      this.retire(e)
      return false
    }
    this.pending.set(id, task)
    if (this.pending.size === 1) this.watch()
    return true
  }
}
