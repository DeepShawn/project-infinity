/** A Canvas2D blit of pixels calculated by the same Rust game that
 * normally fills the device surface. Keep CSS hit testing independent
 * of the size of the backing store. */
import type { Game } from './wasm/infinity.js'

export function resolution(paper: boolean): number {
  const normal = Math.min(devicePixelRatio || 1, 3)
  if (!paper) return normal
  const w = Math.max(innerWidth, 1), h = Math.max(innerHeight, 1)
  return Math.fround(Math.min(normal, 1.5, 1600 / Math.max(w,h), Math.sqrt(510000 / (w*h))))
}

export class Paper {
  private context: CanvasRenderingContext2D
  private image?: ImageData

  constructor(private view: HTMLCanvasElement, private memory: WebAssembly.Memory) {
    const c = view.getContext('2d', { alpha: false })
    if (!c) throw new Error('浏览器未能创建二维画布')
    this.context = c
  }
  resize(dpr: number): void {
    const w = Math.max(1, Math.round(Math.fround(innerWidth * dpr)))
    const h = Math.max(1, Math.round(Math.fround(innerHeight * dpr)))
    if (this.view.width === w && this.view.height === h) return
    this.view.width = w
    this.view.height = h
    this.image = undefined
  }
  present(game: Game): void {
    const {width, height} = this.view
    const start = game.raster(width, height)
    const buffer = this.memory.buffer
    if (!start || start + width * height * 4 > buffer.byteLength) throw new Error('画幅已改变，请重新打开画面')
    // memory.grow detaches the old ArrayBuffer. Check both identity and
    // position after *every* call into Wasm. Never cache a detached view.
    if (!this.image || this.image.data.buffer !== buffer || this.image.data.byteOffset !== start) {
      const pixels = new Uint8ClampedArray(buffer, start, width * height * 4)
      this.image = new ImageData(pixels, width, height)
    }
    this.context.putImageData(this.image, 0, 0)
  }
}
