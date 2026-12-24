/** How the device is held and turned, in the axes of the screen: right, up, out. */
type Asking = { requestPermission?: () => Promise<string> }
type Three = [number, number, number]

export const able = (): boolean => 'DeviceMotionEvent' in window && navigator.maxTouchPoints > 0

/** iOS reports the pull of gravity, everyone else what it feels like to resist it. */
const APPLE = /iP(hone|ad|od)/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)

/** Turns the axes of the device into those of the screen, which rotates with the picture. At 90
 *  degrees the device was turned to the left: its right side points up, its top to the left. */
export function onScreen(x: number, y: number, z: number, angle: number): Three {
  const a = (angle * Math.PI) / 180
  const c = Math.round(Math.cos(a)), s = Math.round(Math.sin(a))
  return [x * c - y * s, y * c + x * s, z]
}

let listening = false
export async function listen(tilt: (v: Three) => void, spin: (v: Three) => void): Promise<boolean> {
  if (listening) return true
  const ask = (DeviceMotionEvent as unknown as Asking).requestPermission
  if (ask) try { if ((await ask.call(DeviceMotionEvent)) !== 'granted') return false } catch { return false }
  listening = true
  addEventListener('devicemotion', (e) => {
    const angle = screen.orientation?.angle ?? (window as { orientation?: number }).orientation ?? 0
    const g = e.accelerationIncludingGravity
    const k = (APPLE ? 1 : -1) / 9.81
    if (g && g.x !== null && g.y !== null && g.z !== null) tilt(onScreen(g.x * k, g.y * k, g.z * k, angle))
    const r = e.rotationRate
    const d = Math.PI / 180
    // beta turns about the device's right, gamma about its up, alpha about its outward axis.
    if (r && r.alpha !== null && r.beta !== null && r.gamma !== null) spin(APPLE ? onScreen(r.alpha * d, r.beta * d, r.gamma * d, angle) : onScreen(r.beta * d, r.gamma * d, r.alpha * d, angle))
  })
  return true
}
