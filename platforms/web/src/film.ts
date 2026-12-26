/** Plays the real game inside a frame of the page and watches how fast its pictures come. */
export type View = { name: string; screen: string; code: string; ready?: string | null }
/** Pictures a second, the time of the slowest one in twenty, and the memory of the engine. */
export type Pace = { fps: number; slow: number; memory: number }
type Inside = Window & { infinity?: { frames: number; memory(): number; game: { screen(): string; home(): void; open(c: string): boolean; stats(): string; spot(key: string): Float32Array | undefined; peek(): string } } }
export class Stopped extends Error {}

export class Film {
  private readonly frame = document.createElement('iframe')
  private times = 0
  stopped = false
  constructor(box: HTMLElement) {
    this.frame.title = '正在测量的游戏'
    this.frame.tabIndex = -1
    box.replaceChildren(this.frame)
  }
  private get inside(): Inside { return this.frame.contentWindow as Inside }
  private wait(ms: number): Promise<void> { return new Promise((ok, no) => setTimeout(() => (this.stopped ? no(new Stopped()) : ok()), ms)) }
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
    if (!v.ready) return
    const g = this.inside.infinity!.game
    await this.until(() => !!g.spot(v.ready!) && (JSON.parse(g.peek()) as { solid: boolean }).solid, 120_000)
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
  stats(): { backend: string; gpu: string; width: number; height: number } { return JSON.parse(this.inside.infinity!.game.stats()) }
  async watch(settle: number, time: number): Promise<Pace> {
    await this.wait(settle)
    const w = this.inside, gaps: number[] = []
    let on = true, last = 0, seen = w.infinity!.frames
    const from = performance.now(), first = seen
    const f = (t: number) => { if (!on) return; if (w.infinity && w.infinity.frames !== seen) { if (last) gaps.push(t - last); last = t; seen = w.infinity.frames } w.requestAnimationFrame(f) }
    w.requestAnimationFrame(f)
    await this.wait(time)
    on = false
    const took = performance.now() - from
    gaps.sort((a, b) => a - b)
    return { fps: ((w.infinity!.frames - first) * 1000) / took, slow: gaps[Math.floor(gaps.length * 0.95)] ?? took, memory: w.infinity!.memory() }
  }
  close(): void { this.stopped = true; this.frame.remove() }
}
