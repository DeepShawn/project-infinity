/** Starts the engine and passes on what happens to the page. The game itself is in Rust. */
import { handbook } from './handbook'
import init, { Game } from './wasm/infinity.js'
import { engineModule } from './engine-module'
import fontUrl from '../../../assets/fonts/opening.otf?url'
import { extendFont } from './letters'
import { Graphics } from './graphics'
import { Paper, resolution } from './paper'
import { Page } from './host'
import { ReserveWatch } from './reserve'
import * as motion from './motion'
import { Sound } from './sound'
import { Store } from './store'
import { coldStart } from './install'

declare const __BUILD__: string
const el = <T extends Element>(id: string) => document.getElementById(id) as unknown as T
const wait = el<HTMLDivElement>('wait'), note = el<HTMLParagraphElement>('note')
const query = new URLSearchParams(location.search)
const ticks = el<SVGGElement>('ticks'), reading = el('reading'), decoded = el('frame-count')

// The arc follows bytes consumed. Each outer mark lights up only after
// its frame passes CRC and decompression. Reading can run ahead of decoding.
function unpacked(count: number, total: number) {
  if (count === 0) {
    if (ticks.childElementCount) reading.textContent = '重新读取'
    ticks.replaceChildren()
    for (let i = 0; i < total; i++) {
      const tick = document.createElementNS('http://www.w3.org/2000/svg', 'path')
      tick.setAttribute('d', 'M0 -51V-55')
      tick.setAttribute('transform', `rotate(${(i + 0.5) * 360 / total})`)
      ticks.append(tick)
    }
  } else ticks.children[count - 1].classList.add('lit')
  decoded.textContent = String(count).padStart(2, '0') + ' / ' + total
}

function progress(k: number): void { el<SVGCircleElement>('arc').style.strokeDashoffset = String(1 - Math.min(1, k)) }
/** Says plainly that something is wrong, and what can be done. */
function trouble(text: string, ...buttons: [string, () => void][]): void {
  note.textContent = text
  for (const [name, f] of buttons) { const b = document.createElement('button'); b.textContent = name; b.onclick = f; note.append(b) }
  wait.inert = false
  wait.classList.remove('gone')
}
function safe(): [number, number, number, number] {
  const s = getComputedStyle(el<HTMLDivElement>('edges'))
  return [s.paddingLeft, s.paddingTop, s.paddingRight, s.paddingBottom].map((v) => parseFloat(v) || 0) as [number, number, number, number]
}

/** A late cursor must finish before Wasm reads the profile. With the
 * database locked, a player may explicitly opt into an isolated session. */
async function playerStore(store: Store): Promise<Store> {
  if (!store.waiting && !store.unavailable) return store
  // Keep the live game handle absent until its very first profile is ready.
  const boot = window as Window & { infinityLoading?: Store }
  boot.infinityLoading = store
  const decision = new Promise<Store>(resolve => {
    let visiting = false
    const visit = () => { visiting = true; store.abandon(); resolve(Store.blank()) }
    const failed = () => trouble('无法读取本机存档。本轮进度只在此页保留。\n',
      ['临时游玩', visit], ['重新读取', () => location.reload()])
    if (store.unavailable) failed()
    else {
      trouble('正在读取本机存档…\n也可临时游玩，离开后本轮进度会消失。\n', ['临时游玩', visit])
      void store.loaded().then(() => {
        if (visiting) return
        if (store.unavailable) failed()
        else resolve(store)
      })
    }
  })
  const chosen = await decision
  delete boot.infinityLoading
  note.replaceChildren()
  return chosen
}

async function start(): Promise<void> {
  await coldStart()
  const voice = new Sound()
  const [module, font, initial] = await Promise.all([engineModule(progress, unpacked, bytes => { reading.textContent = `从 ${Math.floor(bytes / 1024)} KiB 续传` }), fetch(fontUrl).then((r) => r.arrayBuffer()), query.has('lab') ? Store.blank() : Store.open()])
  const { memory } = await init({ module_or_path: module })
  reading.textContent = '启动引擎'
  progress(0.95)
  const store = await playerStore(initial)
  const phone = matchMedia('(pointer: coarse)').matches && navigator.maxTouchPoints > 0
  const caps = new Float32Array([+matchMedia('(any-pointer: fine)').matches, +phone, +motion.able(), navigator.hardwareConcurrency || 2, (navigator as { deviceMemory?: number }).deviceMemory ?? 0])
  let view = el<HTMLCanvasElement>('view')
  const page = new Page(store, voice, module, __BUILD__)
  const graphics = new Graphics()
  let paper: Paper | undefined
  await graphics.choose()
  const launch = async (): Promise<Game> => {
    for (;;) {
      if (graphics.kind === 'paper') {
        reading.textContent = '以纸上星海模式展开'
        paper = new Paper(view, memory)
        paper.resize(resolution(true))
        return Game.paper(view.width, view.height, new Uint8Array(font), page as never, caps, navigator.userAgent)
      }
      try {
        const dpr = resolution(false)
        view.width = Math.round(innerWidth * dpr)
        view.height = Math.round(innerHeight * dpr)
        // Match wgpu-hal's attributes on the actual game canvas. No
        // sacrificial extra WebGL context on devices with a small quota.
        const gpu = graphics.kind === 'webgpu'
        if (!gpu && !view.getContext('webgl2', {antialias:false})) throw new Error('WebGL 2 不可用')
        return await Game.create(view, new Uint8Array(font), page as never, gpu, caps, navigator.userAgent)
      } catch (e) {
        if (graphics.kind === 'webgpu') {
          console.warn('WebGPU 无法使用，改用 WebGL 2', e)
          graphics.failed()
        } else {
          console.warn('改用纸上星海模式', e)
          graphics.paper()
        }
        // A canvas keeps its first kind of context for ever.
        const other = view.cloneNode() as HTMLCanvasElement
        view.replaceWith(other)
        view = other
      }
    }
  }
  const game = await launch()
  page.game = game
  if (query.has('tier')) game.quality(Number(query.get('tier')))
  const reserve = new ReserveWatch(phone, caps[4]!)
  const bytes = () => memory.buffer.byteLength + page.workerBytes
  Object.assign(window, { infinity: { game, page, voice, store, build: __BUILD__, frames: 0, memory: bytes } })
  run(game, page, voice, view, graphics, store, paper, (t) => reserve.sample(t, bytes()))
}

function run(game: Game, page: Page, voice: Sound, view: HTMLCanvasElement, graphics: Graphics, store: Store, paper: Paper | undefined, pressure: (time: number) => boolean): void {
  let alive = true, frames = 0, last = 0
  const dead = (e: unknown) => {
    if (!alive) return
    alive = false
    page.endMotion()
    console.error('∞', e)
    trouble('宇宙出了一点差错。可以从最近一次存档重新开始。\n', ['重新展开', () => location.reload()])
  }
  /** Runs something of the engine; an engine that failed once is not touched again. */
  const safely = (f: () => void) => { if (alive) try { f() } catch (e) { dead(e) } }
  const resize = () => safely(() => {
    const dpr = resolution(!!paper)
    paper?.resize(dpr)
    game.resize(Math.max(innerWidth,1), Math.max(innerHeight,1), dpr, ...safe())
  })
  resize()
  addEventListener('resize', resize)
  screen.orientation?.addEventListener('change', () => setTimeout(resize, 120))

  const pointer = (kind: number) => (e: PointerEvent) => {
    e.preventDefault()
    if (kind === 0) { voice.wake(); view.setPointerCapture?.(e.pointerId); view.focus({ preventScroll: true }) }
    if (kind === 2) voice.wake()
    // When the finger was there, and not when the page had time to notice. Some clocks are strange.
    const now = performance.now()
    safely(() => game.pointer(kind, e.pointerId, e.clientX, e.clientY, e.pointerType === 'mouse', Math.max(0, e.button), Math.abs(e.timeStamp - now) < 5000 ? e.timeStamp : now))
  }
  view.addEventListener('pointerdown', pointer(0))
  view.addEventListener('pointermove', pointer(1))
  view.addEventListener('pointerup', pointer(2))
  view.addEventListener('pointercancel', pointer(3))
  view.addEventListener('wheel', (e) => { e.preventDefault(); const k = e.deltaMode === 1 ? 30 : 1; safely(() => game.wheel(e.clientX, e.clientY, e.deltaX * k, e.deltaY * k, e.ctrlKey)) }, { passive: false })
  // Safari's own gestures, menus and double-tap zoom stay out of the way.
  for (const n of ['gesturestart', 'gesturechange', 'contextmenu', 'dblclick', 'selectstart']) document.addEventListener(n, (e) => { if (!(e.target as Element).closest?.('dialog')) e.preventDefault() }, { passive: false })
  view.addEventListener('touchstart', (e) => e.preventDefault(), { passive: false })
  addEventListener('keydown', (e) => { if (e.metaKey || e.ctrlKey || e.altKey || document.querySelector('dialog')) return; voice.wake(); safely(() => {
    let used = game.key(e.code, true)
    // Letters too, for whoever writes a program with a real keyboard.
    if (!e.isComposing && [...e.key].length === 1) { game.letter(e.key); used ||= e.key === ' ' || e.key === '/' || e.key === "'" }
    if (used) e.preventDefault()
  }) })
  addEventListener('keyup', (e) => safely(() => { game.key(e.code, false) }))
  addEventListener('blur', () => safely(() => { for (const k of ['KeyW', 'KeyA', 'KeyS', 'KeyD', 'KeyQ', 'KeyE', 'KeyR', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']) game.key(k, false) }))

  // "Back" on Android closes what is open instead of leaving the game.
  const guard = () => history.pushState({ infinity: true }, '')
  let guarded = false
  view.addEventListener('pointerup', () => { if (!guarded) { guarded = true; guard() } })
  let reader: HTMLDialogElement | undefined
  addEventListener('popstate', () => {
    if (!guarded) return
    if (reader) { reader.close(); guard(); return }
    safely(() => { if (!game.handles_back()) { guarded = false } else { game.back(); guard() } })
  })
  const visit = () => { const c = Page.code(); if (c) { history.replaceState(history.state, '', location.pathname + location.search); safely(() => game.open(c)) } }
  addEventListener('hashchange', visit)

  let shown = true
  const see = (on: boolean) => { if (on === shown) return; shown = on; safely(() => { if (on) game.show(); else game.hide() }); if (on) { voice.wake(); last = 0 } else voice.rest() }
  // A Rust host callback runs while the game is mutably borrowed. Defer
  // hide/show until that frame has returned. Keep the existing graphics device.
  page.read = key => queueMicrotask(() => safely(() => {
    if (reader || document.querySelector('dialog')) return
    reader = handbook(code => {
      reader = undefined
      see(!document.hidden)
      if (code) safely(() => game.open(code))
    }, key)
    see(false)
  }))
  document.addEventListener('visibilitychange', () => see(!document.hidden && !reader))
  addEventListener('pagehide', () => see(false))
  addEventListener('pageshow', () => see(!reader))
  // Phones take the graphics device away from pages they do not show.
  const lost = () => {
    if (!alive) return
    alive = false
    page.endMotion()
    graphics.lost()
    // A loss in the foreground is not preceded by visibilitychange. Checkpoint before
    // reloading, and keep this tab's destination separate from other tabs' saves.
    let screen = ''
    try {
      screen = game.checkpoint()
      if (shown) game.hide()
    } catch (e) { console.warn('未能保存当前画面', e) }
    voice.rest()
    void store.settled().then((saved) => {
      if (saved && screen) {
        try { sessionStorage.setItem('resume', screen) } catch { /* storage is blocked */ }
      }
      if (document.visibilityState === 'visible') location.reload()
      else document.addEventListener('visibilitychange', () => location.reload(), { once: true })
    })
  }
  view.addEventListener('webglcontextlost', (e) => { e.preventDefault(); lost() })

  try {
    const screen = !store.temporary && sessionStorage.getItem('resume')
    if (screen) {
      sessionStorage.removeItem('resume')
      safely(() => game.resume(screen === '1' ? 'chamber' : screen))
    }
  } catch { /* The game can also start in a private tab. */ }
  visit()
  const tick = (now: number) => {
    if (!alive) return
    requestAnimationFrame(tick)
    // Screens faster than 100 Hz are halved: nobody sees it, and the phone stays cool.
    if (!shown || (last && now - last < (paper ? 30 : 9.4))) return
    const dt = last ? (now - last) / 1000 : 1 / 60
    last = now
    let submitted = false
    safely(() => {
      // One local Wasm flag, not a GPU round trip. Detect a lost device
      // before the next submission even when frames are seconds apart.
      if (game.lost()) { lost(); return }
      if (pressure(now)) game.memory_warning()
      submitted = game.frame(dt)
      if (submitted) {
        paper?.present(game)
        page.drawn(view)
      }
    })
    if (!submitted) return
    const w = window as { infinity?: { frames: number; onPicture?: () => void } }
    frames++
    if (w.infinity) { w.infinity.frames = frames; w.infinity.onPicture?.() }
    if (frames === 2) {
      progress(1)
      wait.inert = true
      wait.classList.add('gone')
      performance.mark('infinity-visible')
      // An install also fetches the second typeface. Two rAFs may arrive
      // before the second rendered frame on high-refresh displays.
      requestAnimationFrame(() => { if (alive) void page.installer.start() })
    }
    if (frames === 3) void extendFont(data => {
      if (alive) game.letters(data)
    })
    if (frames < 400) graphics.frame(frames, now)
  }
  requestAnimationFrame(tick)
}

start().catch((e: unknown) => {
  console.error(e)
  trouble(`宇宙没能展开：${e instanceof Error ? e.message : String(e)}\n`, ['再试一次', () => location.reload()])
})
