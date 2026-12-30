/** Control a versioned offline copy. A tab already running the engine never
 * reloads in response to an install event. Only a deliberate action can do it. */
type Report = { build: string; version: string; ready: number; total: number; failed?: boolean; busy?: boolean }
type Phase = 'inspect' | 'ready' | 'download' | 'applying' | 'damaged' | 'offline' | 'nosave' |
  'busy' | 'disabled' | 'failed' | 'current' | 'repairing' | 'stale' | 'checking'
export type Edition = { build: string; candidate: string; ready: number; total: number; phase: Phase }

function enabled(): boolean {
  try {
    const query = new URLSearchParams(location.search)
    return !query.has('lab') && (location.hostname !== 'localhost' || query.has('sw')) &&
      !!navigator.serviceWorker
  } catch { return false } // Sandboxed frames can expose a getter that throws.
}

function request(worker: ServiceWorker, action: 'report' | 'repair' | 'activate'): Promise<Report> {
  return new Promise((resolve, reject) => {
    const { port1, port2 } = new MessageChannel()
    const stop = () => { clearTimeout(timer); port1.close() }
    const timer = setTimeout(() => { stop(); reject(new Error('离线副本未响应')) }, action === 'repair' ? 45_000 : 3600)
    port1.onmessage = ({ data: v }: MessageEvent<Report>) => {
      stop()
      if (v?.failed || !v?.version || !v.build || !Number.isSafeInteger(v.total) || v.total <= 0 ||
        !Number.isSafeInteger(v.ready) || v.ready < 0 || v.ready > v.total) reject(new Error('离线副本核验失败'))
      else resolve(v)
    }
    try { worker.postMessage(action, [port2]) } catch (e) { stop(); reject(e) }
  })
}

// controllerchange can be dispatched while the worker is still running
// activate. A reload then races cache retirement and clients.claim().
function activated(worker: ServiceWorker): Promise<boolean> {
  return new Promise(resolve => {
    const done = () => {
      worker.removeEventListener('statechange', check)
      clearTimeout(timer)
      resolve(worker.state === 'activated')
    }
    const check = () => {
      if (worker.state === 'activated' || worker.state === 'redundant') done()
    }
    const timer = setTimeout(done, 3800)
    worker.addEventListener('statechange', check)
    check()
  })
}

async function take(worker: ServiceWorker): Promise<'busy' | 'damaged' | 'failed'> {
  const sw = navigator.serviceWorker
  const before = sw.controller
  let changed!: () => void
  const moved = new Promise<void>(resolve => { changed = resolve })
  sw.addEventListener('controllerchange', changed)
  try {
    const next = await request(worker, 'activate')
    if (next.busy) return 'busy'
    if (next.ready !== next.total) return 'damaged'
    if (sw.controller === before) await Promise.race([moved, new Promise(r => setTimeout(r, 3800))])
    if (!await activated(worker) || sw.controller !== worker) return 'failed'
    location.reload()
    return await new Promise<never>(() => {})
  } finally { sw.removeEventListener('controllerchange', changed) }
}

/** Only an already installed candidate, before loading any game state. No
 * network call on the start path, and no reload loop with a blocked worker. */
export async function coldStart(): Promise<void> {
  try {
    if (!enabled() || !navigator.serviceWorker.controller) return
    const reg = await navigator.serviceWorker.getRegistration()
    if (reg?.scope === new URL('./', location.href).href && reg.waiting?.state === 'installed') {
      await take(reg.waiting)
    }
  } catch { /* fall through to the saved version */ }
}

export class Installer {
  readonly view: Edition
  private reg?: ServiceWorkerRegistration
  private watching = new WeakSet<ServiceWorker>()
  private target?: ServiceWorker
  private operation = false
  private checking = false
  private generation = 0
  private supported = enabled()

  constructor(build: string, private readonly save: () => Promise<boolean>, private readonly resume: () => void) {
    this.view = { build, candidate: '', ready: 0, total: 0, phase: this.supported ? 'inspect' : 'disabled' }
  }

  /** Start after the first paint, even if there was no controller at boot. */
  async start(): Promise<void> {
    if (!this.supported) return
    try {
      const sw = navigator.serviceWorker
      // A failed network revalidation is independent of the local copy.
      // Consult the registration for this directory only. A parent worker
      // on the same Pages origin may control a first visit.
      const reg = await sw.register('./sw.js', { updateViaCache: 'none' })
        .catch(() => sw.getRegistration())
      if (!reg || reg.scope !== new URL('./', location.href).href) {
        this.view.phase = 'failed'
        return
      }
      this.reg = reg
      const inspect = () => { if (!this.operation) void this.scan() }
      reg.addEventListener('updatefound', () => { this.watch(reg.installing); inspect() })
      sw.addEventListener('controllerchange', inspect)
      this.watch(reg.installing)
      this.watch(reg.active)
      this.watch(reg.waiting)
      await this.scan()
    } catch { this.view.phase = 'failed' }
  }

  private watch(worker: ServiceWorker | null): void {
    if (!worker || this.watching.has(worker)) return
    this.watching.add(worker)
    worker.addEventListener('statechange', () => {
      if (!this.operation) void this.scan(worker.state === 'redundant' ? 'failed' : undefined)
    })
  }

  private async scan(note?: Phase): Promise<void> {
    if (!this.reg) return
    const ticket = ++this.generation
    const { active, waiting, installing } = this.reg
    this.watch(waiting)
    this.watch(installing)
    const [here, there] = await Promise.all([active, waiting].map(
      worker => worker ? request(worker, 'report').catch(() => undefined) : undefined,
    ))
    if (ticket !== this.generation) return
    const valid = here?.build === this.view.build
    this.target = there?.ready && there.ready === there.total ? waiting ?? undefined : undefined
    const phase = note && note !== 'current' ? note : installing ? 'download' : !active || !here ? 'failed' :
      !valid ? 'stale' : here.ready < here.total || (waiting && !this.target) ? 'damaged' :
      this.checking && !waiting ? 'checking' : note ?? 'ready'
    Object.assign(this.view, {
      ready: valid ? here.ready : 0, total: valid ? here.total : 0, phase,
      candidate: this.target ? there?.build ?? '' : '',
    })
  }

  /** Called by Wasm during a frame. Delay any re-entry into Wasm until after it returns. */
  act(action: string): void {
    if (!this.supported || this.operation) return
    if (action === 'inspect') { void this.scan(); return }
    if (action === 'check' && this.reg) {
      if (!this.checking) {
        this.checking = true
        const reg = this.reg
        queueMicrotask(() => { void this.check(reg) })
      }
      void this.scan()
      return
    }
    if (action === 'apply' && !this.target) return
    this.operation = true
    ++this.generation
    this.view.phase = action === 'apply' ? 'applying' : action === 'repair' ? 'repairing' : 'inspect'
    queueMicrotask(() => { void this.run(action) })
  }

  // A registration may queue update() behind a closing handbook tab for
  // minutes. Keep a single request in flight without locking local inspection
  // or repair. A late result must not interrupt saves or activation.
  private async check(reg: ServiceWorkerRegistration): Promise<void> {
    let note: Phase | undefined
    try {
      await reg.update()
      this.watch(reg.installing)
      if (!reg.installing && !reg.waiting) note = 'current'
    } catch { note = navigator.onLine ? 'failed' : 'offline' }
    finally {
      this.checking = false
      if (reg === this.reg && !this.operation) await this.scan(note)
    }
  }

  private async run(action: string): Promise<void> {
    let note: Phase | undefined
    try {
      const reg = this.reg
      if (!reg) { await this.start(); return }
      if (action === 'apply') {
        const worker = this.target
        if (!worker || worker !== reg.waiting) note = 'failed'
        else if (!await this.save()) note = 'nosave'
        else if (worker === reg.waiting) note = await take(worker)
      } else if (action === 'repair') {
        for (const worker of [reg.active, reg.waiting]) {
          if (worker && (await request(worker, 'repair')).failed) note = 'failed'
        }
      }
    } catch { note = navigator.onLine ? 'failed' : 'offline' }
    finally {
      if (action === 'apply') this.resume()
      this.operation = false
      await this.scan(note)
    }
  }
}
