/** How the device is held and turned, in the axes of the screen: right, up, out. */
type Asking = { requestPermission?: () => Promise<string> }
type Three = [number, number, number]

// A coarse touch pointer can be present even when the browser reports zero
// simultaneous contacts. Only a delivered sample establishes live input.
export const able = (): boolean =>
  typeof DeviceMotionEvent !== 'undefined' && (navigator.maxTouchPoints > 0 || matchMedia('(pointer: coarse)').matches)

/** iOS reports the pull of gravity, everyone else what it feels like to resist it. */
const APPLE = /iP(hone|ad|od)/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)

/** Turns the axes of the device into those of the screen, which rotates with the picture. At 90
 *  degrees the device was turned to the left: its right side points up, its top to the left. */
export function onScreen(x: number, y: number, z: number, angle: number): Three {
  const a = (angle * Math.PI) / 180
  const c = Math.round(Math.cos(a)), s = Math.round(Math.sin(a))
  return [x * c - y * s, y * c + x * s, z]
}

/** One lease per active view. A pending permission reply from a closed
 * view must not reattach a listener or affect a later attempt. */
export class MotionPort {
  private generation = 0
  private granted = false
  private detach?: () => void

  stop(): void {
    ++this.generation
    this.detach?.()
    delete this.detach
  }
  async listen(interactive: boolean, answer: (ok: boolean) => void, tilt: (v: Three) => void, spin: (v: Three) => void): Promise<void> {
    this.stop()
    const epoch = this.generation
    const current = () => epoch === this.generation
    let ok = able()
    if (ok) try {
      const ask = (DeviceMotionEvent as unknown as Asking).requestPermission
      if (ask && !this.granted) {
        ok = interactive && (await ask.call(DeviceMotionEvent)) === 'granted'
      }
    } catch { ok = false }
    // Even in browsers without a prompt the Wasm stack must unwind first.
    await Promise.resolve()
    if (!current()) return
    if (!ok) { answer(false); return }
    this.granted = true
    const receive = (e: DeviceMotionEvent) => {
      if (!current() || document.hidden) return
      const angle = screen.orientation?.angle ?? (window as { orientation?: number }).orientation ?? 0
      const g = e.accelerationIncludingGravity
      const k = (APPLE ? 1 : -1) / 9.81
      if (g && g.x !== null && g.y !== null && g.z !== null && [g.x,g.y,g.z].every(Number.isFinite)) {
        tilt(onScreen(g.x * k, g.y * k, g.z * k, angle))
      }
      const r = e.rotationRate
      const d = Math.PI / 180
      if (r && r.alpha !== null && r.beta !== null && r.gamma !== null && [r.alpha,r.beta,r.gamma].every(Number.isFinite)) {
        spin(APPLE
          ? onScreen(r.alpha * d, r.beta * d, r.gamma * d, angle)
          : onScreen(r.beta * d, r.gamma * d, r.alpha * d, angle))
      }
    }
    this.detach = () => removeEventListener('devicemotion', receive)
    addEventListener('devicemotion', receive)
    answer(true)
  }
}
