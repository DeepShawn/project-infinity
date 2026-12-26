/** The services of the page, as the engine expects them (see `Page` in rust/src/lib.rs). */
import type { Game } from './wasm/infinity.js'
import { listen } from './motion'
import type { Sound } from './sound'
import type { Store } from './store'

const CODE = /[#&]w=([A-Za-z0-9_-]+)/

export class Page {
  game: Game | undefined
  private readonly worker: Worker | undefined
  private ready = false
  private readonly file = document.createElement('input')

  constructor(private readonly store: Store, private readonly voice: Sound, module: WebAssembly.Module) {
    try {
      const w = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module', name: 'infinity' })
      w.onmessage = ({ data }: MessageEvent<{ ready?: true; id: number; out: Uint8Array }>) => {
        if (data.ready) this.ready = true
        else this.game?.done(data.id, data.out)
      }
      w.onerror = (e) => { console.warn('后台线程不可用', e.message); this.ready = false }
      w.postMessage({ module })
      this.worker = w
    } catch (e) { console.warn('没有后台线程', e) }
    this.file.type = 'file'
    this.file.onchange = async () => {
      const f = this.file.files?.[0]
      if (f && f.size < 64e6) this.game?.file(f.name, new Uint8Array(await f.arrayBuffer()))
      this.file.value = ''
    }
  }
  load(key: string): Uint8Array | undefined { return this.store.get(key) }
  save(key: string, data?: Uint8Array): void { this.store.set(key, data) }
  sound(data: Uint8Array, lasting: boolean): void { this.voice.send(data, lasting) }
  buzz(ms: number): void { try { navigator.vibrate?.(ms) } catch { /* not allowed here */ } }
  copy(text: string): boolean {
    if (!navigator.clipboard) return false
    void navigator.clipboard.writeText(text).catch((e: unknown) => console.warn('无法复制', e))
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
    const d = document.createElement('dialog')
    const h = document.createElement('h2')
    h.textContent = title
    const t = document.createElement(long ? 'textarea' : 'input')
    t.value = text
    t.setAttribute('aria-label', title)
    t.autocomplete = 'off'
    t.spellcheck = false
    const row = document.createElement('div')
    let done = false
    const end = (answer?: string) => { if (done) return; done = true; d.close(); d.remove(); this.game?.text(answer); document.getElementById('view')?.focus() }
    for (const [name, f] of [['取消', () => end()], ['确定', () => end(t.value)]] as const) {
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
    if (!long) t.select()
  }
  exports(name: string, data: Uint8Array): boolean {
    this.drop(name, new Blob([data.slice()], { type: 'application/octet-stream' }))
    return true
  }
  imports(): void { this.file.click() }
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
  wantMotion(): void { void listen((v) => this.game?.tilt(...v), (v) => this.game?.spin(...v)) }
  lab(): void { location.assign('./lab.html') }
  fullscreen(): void {
    const e = document.documentElement
    if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined)
    else void e.requestFullscreen?.({ navigationUI: 'hide' }).catch(() => undefined)
  }
  clock(): number { return performance.now() / 1000 }
  submit(id: number, task: Uint8Array): boolean {
    if (!this.worker || !this.ready) return false
    this.worker.postMessage({ id, task }, [task.buffer])
    return true
  }
}
