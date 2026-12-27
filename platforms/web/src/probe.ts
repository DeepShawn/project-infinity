/** What this device and its browser can do. Everything is tried out, nothing is guessed from names. */
export type Finding = { name: string; value: string; good?: boolean }

const wasm = (bytes: number[]) => WebAssembly.validate(new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0, ...bytes]))
const SIMD = [1, 5, 1, 0x60, 0, 1, 0x7b, 3, 2, 1, 0, 10, 10, 1, 8, 0, 0x41, 0, 0xfd, 0x0f, 0xfd, 0x62, 0x0b]

/** Pictures a second that the screen can show. */
export function rhythm(n = 40): Promise<number> {
  return new Promise((done) => {
    const at: number[] = []
    const f = (t: number) => { at.push(t); if (at.length <= n) requestAnimationFrame(f); else { const d = at.slice(1).map((v, i) => v - at[i]!).sort((a, b) => a - b); done(1000 / d[d.length >> 1]!) } }
    requestAnimationFrame(f)
  })
}
export async function graphics(): Promise<{ webgpu?: string; webgl?: string; texture: number }> {
  let webgpu: string | undefined, texture = 0
  try {
    const a = (await navigator.gpu?.requestAdapter()) as { info: Record<'vendor' | 'architecture' | 'device' | 'description', string>; limits: { maxTextureDimension2D: number } } | null | undefined
    if (a) { const i = a.info; webgpu = [i.vendor, i.architecture, i.device, i.description].filter(Boolean).join(' ') || '可用'; texture = a.limits.maxTextureDimension2D }
  } catch { /* Then there is none. */ }
  const gl = document.createElement('canvas').getContext('webgl2')
  let webgl: string | undefined
  if (gl) {
    const x = gl.getExtension('WEBGL_debug_renderer_info')
    webgl = String(gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER))
    texture = Math.max(texture, Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)))
    gl.getExtension('WEBGL_lose_context')?.loseContext()
  }
  return { ...(webgpu ? { webgpu } : {}), ...(webgl ? { webgl } : {}), texture }
}
export async function probe(): Promise<Finding[]> {
  const nav = navigator as Navigator & { deviceMemory?: number }
  const [g, hz] = await Promise.all([graphics(), rhythm()])
  const room = await nav.storage?.estimate?.().catch(() => undefined)
  const asks = typeof (globalThis as { DeviceMotionEvent?: { requestPermission?: unknown } }).DeviceMotionEvent?.requestPermission === 'function'
  const yes = (name: string, good: boolean, more = ''): Finding => ({ name, value: good ? more || '可用' : '没有', good })
  return [
    yes('WebGPU', !!g.webgpu, g.webgpu),
    yes('WebGL 2', !!g.webgl, g.webgl),
    { name: '最大贴图', value: `${g.texture} 像素` },
    { name: '屏幕', value: `${screen.width} × ${screen.height}，每点 ${Math.round(devicePixelRatio * 100) / 100} 像素，${Math.round(hz)} 赫兹` },
    { name: '处理器线程', value: String(nav.hardwareConcurrency ?? '未知') },
    { name: '内存', value: nav.deviceMemory ? `${nav.deviceMemory} GB 或更多` : '浏览器不说' },
    yes('WebAssembly SIMD', wasm(SIMD)),
    yes('共享内存多线程', typeof SharedArrayBuffer !== 'undefined' && crossOriginIsolated, '可用'),
    yes('后台线程', typeof Worker !== 'undefined'),
    yes('音频工作线程', typeof AudioWorkletNode !== 'undefined'),
    yes('动作感应', typeof DeviceMotionEvent !== 'undefined' && (navigator.maxTouchPoints > 0 || matchMedia('(pointer: coarse)').matches), asks ? '可用，需要允许' : '可用'),
    yes('振动', typeof nav.vibrate === 'function' && matchMedia('(pointer: coarse)').matches),
    yes('离线游玩', !!nav.serviceWorker?.controller, '已保存在本机'),
    { name: '存储空间', value: room?.quota ? `用了 ${((room.usage ?? 0) / 1e6).toFixed(1)} MB，最多 ${(room.quota / 1e9).toFixed(1)} GB` : '浏览器不说' },
  ]
}
