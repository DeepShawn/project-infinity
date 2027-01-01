/** Plays the real game inside a frame of the page and watches how fast its pictures come. */
export type View = { name: string; screen: string; code: string; ready?: string | null }
/** Successful presentation requests, with wall-clock gaps in milliseconds.
 * memory counts linear pages of the main and worker Wasm modules only.
 * lensBytes counts the unpadded pixel payload of one GPU image. */
export type Pace = {
  fps: number; slow: number; median: number; max: number; memory: number
  lead: number; tail: number; stall: number
  lensWidth: number; lensHeight: number; lensBytes: number; lensIdle: number
  frames: number; elapsed: number; tier: number; scale: number; width: number; height: number
  warnings: number; webs: number; galaxies: number; terrain: number; terrainDrawn: number; terrainIndices: number; pieces: number; pieceLimit: number; backend: string
}
type Stats = Pick<Pace, 'backend' | 'width' | 'height' | 'tier' | 'scale' | 'warnings' | 'webs' | 'galaxies' | 'terrain' | 'terrainDrawn' | 'terrainIndices' | 'pieces' | 'pieceLimit' | 'lensWidth' | 'lensHeight' | 'lensBytes' | 'lensIdle'> & { gpu: string; transitioning: boolean }
type Inside = Window & { infinity?: { frames: number; memory(): number; onPicture?: () => void; game: { screen(): string; home(): void; open(c: string): boolean; stats(): string; spot(key: string): Float32Array | undefined; peek(): string } } }
export class Stopped extends Error {}

export class Film {
  private readonly frame = document.createElement('iframe')
  private times = 0
  private cancel?: () => void
  stopped = false
  constructor(box: HTMLElement) {
    this.frame.title = '正在测量的游戏'
    this.frame.tabIndex = -1
    box.replaceChildren(this.frame)
  }
  private get inside(): Inside { return this.frame.contentWindow as Inside }
  private wait(ms: number): Promise<void> {
    if (this.stopped) return Promise.reject(new Stopped())
    return new Promise((ok, no) => {
      const timer = setTimeout(() => { this.cancel = undefined; ok() }, ms)
      this.cancel = () => { clearTimeout(timer); this.cancel = undefined; no(new Stopped()) }
    })
  }
  private async until(f: () => boolean | undefined, limit = 90_000): Promise<void> {
    const from = performance.now()
    while (!f()) { if (performance.now() - from > limit) throw new Error('等得太久了'); await this.wait(60) }
  }
  /** Starts the game anew in one view. */
  async play(v: View, tier: number, gpu: string): Promise<void> {
    // The number makes it a new page even when only the part behind # has changed.
    this.frame.src = `./?lab=${++this.times}&tier=${tier}&gpu=${gpu}${v.code ? `#w=${v.code}` : ''}`
    const now = this.times
    await this.until(() => this.inside?.location.search.includes(`lab=${now}&`) && (this.inside.infinity?.frames ?? 0) > 3 && this.inside.infinity!.game.screen() === v.screen)
    await this.loaded(v)
  }
  private async loaded(v: View): Promise<void> {
    // The plain surface has no city marker. Both surface views still
    // need an actual terrain submission before the warmup can begin.
    if (!v.ready && v.screen !== 'explore') return
    const g = this.inside.infinity!.game
    await this.until(() => {
      if (v.ready && !g.spot(v.ready)) return false
      if (v.screen === 'explore') {
        const s = this.stats()
        return !s.transitioning && s.terrainDrawn > 0 && (JSON.parse(g.peek()) as { solid: boolean }).solid
      }
      if (v.ready === 'photon-clock') {
        const stats = this.stats()
        return stats.lensBytes > 0 && stats.lensIdle === 0
      }
      return true
    }, 120_000)
  }
  /** Goes to another view without starting anew. */
  async go(v: View): Promise<void> {
    const g = this.inside.infinity!.game
    g.home()
    await this.until(() => g.screen() === 'home')
    if (!v.code) return
    await this.wait(300)
    g.open(v.code)
    await this.until(() => g.screen() === v.screen)
    await this.loaded(v)
  }
  stats(): Stats { return JSON.parse(this.inside.infinity!.game.stats()) }
  async watch(settle: number, time: number): Promise<Pace> {
    await this.wait(settle)
    const current = this.inside.infinity!, gaps: number[] = []
    const from = performance.now(), first = current.frames
    let last = 0, lead = 0, hidden = document.hidden
    const visibility = () => { hidden ||= document.hidden }
    document.addEventListener('visibilitychange', visibility)
    current.onPicture = () => {
      const t = performance.now()
      if (last) gaps.push(t - last)
      else lead = t - from
      last = t
    }
    try {
      await this.wait(time)
      // Even a short smoke run must contain real pictures, not just calls
      // of requestAnimationFrame while a queue is still full.
      await this.until(() => gaps.length > 0, 30_000)
      if (hidden) throw new Error('页面已离开前台，请保持亮屏重测')
      if (this.inside.infinity !== current) throw new Error('测量期间引擎发生重载')
      const end = performance.now(), elapsed = end - from, tail = end - last, frames = current.frames - first
      const { tier, scale, width, height, warnings, webs, galaxies, terrain, terrainDrawn, terrainIndices, pieces, pieceLimit, backend, lensWidth, lensHeight, lensBytes, lensIdle } = this.stats()
      gaps.sort((a, b) => a - b)
      return {
        lead, tail, stall: Math.max(lead, tail, gaps.at(-1)!),
        frames, elapsed, fps: frames * 1000 / elapsed, slow: gaps[Math.ceil(gaps.length * 0.95) - 1]!,
        median: gaps[Math.floor((gaps.length - 1) / 2)]!, max: gaps.at(-1)!, memory: current.memory(),
        tier, scale, width, height, warnings, webs, galaxies, terrain, terrainDrawn, terrainIndices, pieces, pieceLimit, backend, lensWidth, lensHeight, lensBytes, lensIdle,
      }
    } finally {
      delete current.onPicture
      document.removeEventListener('visibilitychange', visibility)
    }
  }
  close(): void { this.stopped = true; this.cancel?.(); this.frame.remove() }
}
