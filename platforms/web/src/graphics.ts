/**
 * Select the GPU, or a local software surface as a last resort. Whether WebGPU works at all, and
 * which of the two is faster, differs from device to device: so it is tried and measured, never
 * assumed. A broken driver costs one reload, not the game.
 */
type Kind = 'webgpu' | 'webgl' | 'paper'
type Notes = { state?: 'trying' | 'fine' | 'broken' } & { [k in Kind]?: number }
const KEY = 'project-infinity-graphics'
/** Milliseconds per frame that nobody would want to improve on. */
const GOOD = 22

function read(): Notes { try { return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Notes } catch { return {} } }
function write(n: Notes): void { try { localStorage.setItem(KEY, JSON.stringify(n)) } catch { /* A private window: then every start is the first. */ } }

export class Graphics {
  private notes = read()
  private readonly wish = new URLSearchParams(location.search).get('gpu')
  private from = 0
  private at = 0
  kind: Kind = 'webgl'

  /** How often the device was taken away in this tab. Twice is a habit: then WebGL 2 is safer. */
  static losses(): number { try { return Number(sessionStorage.getItem('losses') ?? 0) } catch { return 0 } }

  async choose(): Promise<Kind> {
    this.kind = await this.decide()
    // A start that never reaches a steady picture leaves this mark behind.
    if (this.kind === 'webgpu' && !this.wish) this.mark('trying')
    return this.kind
  }
  private async decide(): Promise<Kind> {
    if (this.wish === 'paper' || Graphics.losses() >= 3) return 'paper'
    const n = this.notes
    if (this.wish) return this.wish === 'webgpu' && Graphics.losses() < 2 ? 'webgpu' : 'webgl'
    if (!navigator.gpu || n.state === 'broken') return 'webgl'
    if (n.state === 'trying') { this.mark('broken'); return 'webgl' }
    if (n.webgpu && n.webgpu > GOOD && (!n.webgl || n.webgl < n.webgpu / 1.15)) return 'webgl'
    try { return (await navigator.gpu.requestAdapter()) ? 'webgpu' : 'webgl' } catch { return 'webgl' }
  }
  private mark(state: NonNullable<Notes['state']>): void { this.notes.state = state; write(this.notes) }
  /** WebGPU could not even start. */
  failed(): void { this.kind = 'webgl'; if (!this.wish) this.mark('broken') }
  paper(): void { this.kind = 'paper' }
  /** The device was taken away while the game was running. */
  lost(): void {
    try { sessionStorage.setItem('losses', String(Graphics.losses() + 1)) } catch { /* private tab */ }
    if (Graphics.losses() > 1 && this.kind === 'webgpu' && !this.wish) this.mark('broken')
  }
  /** Called after every frame of the title screen: measures the first second of steady drawing. */
  frame(n: number, now: number): void {
    if (this.kind === 'paper') return
    if (n === 30) { this.from = now; this.at = n }
    if (!this.from || (n < 90 && now - this.from < 2000)) return
    const ms = (now - this.from) / (n - this.at)
    this.from = 0
    if (this.wish) return
    this.notes[this.kind] = this.notes[this.kind] ? (this.notes[this.kind]! + ms) / 2 : ms
    if (this.kind === 'webgpu') this.notes.state = 'fine'
    write(this.notes)
  }
}
