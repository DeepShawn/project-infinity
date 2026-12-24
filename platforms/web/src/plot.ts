/** Draws what an experiment has seen: curves, or pictures of space. */
export type Line = { name: string; dots: boolean; at: [number, number][] }
export type Plot = { x: string; y: string; even: boolean; lines: Line[] }

/** Six colours that stay apart for every kind of eye on ink; checked, not chosen by eye. */
export const COLOURS = ['#c08c35', '#4a86dc', '#cc5a48', '#2f9a80', '#9a70d8', '#7f9632'] as const
const INK = '#0a0c13', WORDS = 'rgb(236 228 210 / .62)', HAIR = 'rgb(236 228 210 / .11)', AXIS = 'rgb(236 228 210 / .3)'
const HIGH = '⁰¹²³⁴⁵⁶⁷⁸⁹'

const power = (n: number) => `10${n < 0 ? '⁻' : ''}${[...String(Math.abs(n))].map((d) => HIGH[Number(d)]).join('')}`
export function say(v: number): string {
  const a = Math.abs(v)
  if (a === 0) return '0'
  if (a >= 1e-3 && a < 1e6) return String(Number(v.toPrecision(a >= 1000 ? 6 : 4))).replace('-', '−')
  const n = Math.floor(Math.log10(a))
  return `${Number((v / 10 ** n).toPrecision(3))} × ${power(n)}`.replace(/^-/, '−')
}
/** Round numbers between two ends. */
function ticks(a: number, b: number, most: number): number[] {
  const raw = (b - a) / most, p = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 2.5, 5, 10].map((k) => k * p).find((s) => s >= raw) ?? raw
  const out: number[] = []
  for (let i = Math.ceil(a / step - 1e-9); i * step <= b + step * 1e-9; i++) out.push(i * step)
  return out
}
type Ends = { x0: number; x1: number; y0: number; y1: number }

export class Chart {
  private readonly c: CanvasRenderingContext2D
  private readonly tip = document.createElement('div')
  private p: Plot | undefined
  private e: Ends = { x0: 0, x1: 1, y0: 0, y1: 1 }
  private box = { l: 0, t: 0, w: 1, h: 1 }
  /** Every place on the x axis at which something was measured. */
  private xs: number[] = []
  private at = -1
  private shown = 1

  constructor(private readonly canvas: HTMLCanvasElement, label: string) {
    this.c = canvas.getContext('2d')!
    canvas.tabIndex = 0
    canvas.setAttribute('role', 'img')
    canvas.setAttribute('aria-label', label)
    this.tip.className = 'tip'
    this.tip.setAttribute('role', 'status')
    canvas.after(this.tip)
    canvas.addEventListener('pointermove', (e) => this.point(e.offsetX, e.offsetY))
    canvas.addEventListener('pointerdown', (e) => this.point(e.offsetX, e.offsetY))
    canvas.addEventListener('pointerleave', () => this.leave())
    canvas.addEventListener('blur', () => this.leave())
    canvas.addEventListener('keydown', (e) => {
      const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key]
      if (!by || !this.p || this.p.even) return
      e.preventDefault()
      const step = Math.max(1, Math.round(this.xs.length / 60))
      this.at = Math.min(this.xs.length - 1, Math.max(0, this.at < 0 ? (by > 0 ? 0 : this.xs.length - 1) : this.at + by * step))
      this.draw()
    })
    new ResizeObserver(() => this.draw()).observe(canvas)
  }
  show(p: Plot): void {
    this.p = p
    const all = p.lines.flatMap((l) => l.at)
    const span = (k: 0 | 1): [number, number] => all.reduce((s, q) => [Math.min(s[0], q[k]), Math.max(s[1], q[k])] as [number, number], [Infinity, -Infinity] as [number, number])
    let [x0, x1] = span(0), [y0, y1] = span(1)
    if (!(x1 > x0)) { x0 -= 1; x1 += 1 }
    // Amounts begin at nothing unless that would press them flat.
    if (!p.even && y0 > 0 && y0 < y1 * 0.6) y0 = 0
    if (!(y1 > y0)) { y0 -= 1; y1 += 1 }
    const pad = (y1 - y0) * 0.06
    this.e = { x0, x1, y0: y0 === 0 ? 0 : y0 - pad, y1: y1 + pad }
    this.xs = [...new Set(p.lines.flatMap((l) => l.at.map((q) => q[0])))].sort((a, b) => a - b)
    this.at = -1
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches, from = performance.now()
    const step = () => {
      this.shown = calm ? 1 : Math.min(1, (performance.now() - from) / 900)
      this.draw()
      if (this.shown < 1) requestAnimationFrame(step)
    }
    step()
  }
  private leave(): void { this.at = -1; this.near = undefined; this.tip.style.opacity = '0'; this.draw() }
  private near: { line: number; q: [number, number] } | undefined
  private point(px: number, py: number): void {
    if (!this.p) return
    if (this.p.even || this.p.lines.some((l) => l.dots)) {
      let best = 32
      this.near = undefined
      this.p.lines.forEach((l, line) => { for (const q of l.at) { const d = Math.hypot(this.x(q[0]) - px, this.y(q[1]) - py); if (d < best) { best = d; this.near = { line, q } } } })
    } else {
      const x = this.e.x0 + ((px - this.box.l) / this.box.w) * (this.e.x1 - this.e.x0)
      this.at = this.xs.reduce((b, v, i) => (Math.abs(v - x) < Math.abs(this.xs[b]! - x) ? i : b), 0)
    }
    this.draw()
  }
  private x(v: number): number { return this.box.l + ((v - this.e.x0) / (this.e.x1 - this.e.x0)) * this.box.w }
  private y(v: number): number { return this.box.t + this.box.h - ((v - this.e.y0) / (this.e.y1 - this.e.y0)) * this.box.h }

  private draw(): void {
    const { c, p } = this
    const w = this.canvas.clientWidth, h = this.canvas.clientHeight, dpr = Math.min(devicePixelRatio || 1, 3)
    if (!w || !h) return
    if (this.canvas.width !== Math.round(w * dpr) || this.canvas.height !== Math.round(h * dpr)) { this.canvas.width = Math.round(w * dpr); this.canvas.height = Math.round(h * dpr) }
    c.setTransform(dpr, 0, 0, dpr, 0, 0)
    c.clearRect(0, 0, w, h)
    if (!p) return
    c.font = `11px ${getComputedStyle(this.canvas).fontFamily}`
    if (p.even) this.space(w, h)
    else this.axes(w, h, p)
    c.save()
    c.beginPath()
    c.rect(0, 0, p.even ? w : this.box.l + this.box.w * this.shown + (this.shown < 1 ? 0 : 8), h)
    c.clip()
    c.globalAlpha = p.even ? this.shown : 1
    p.lines.forEach((l, i) => this.line(l, COLOURS[i % COLOURS.length]!))
    c.restore()
    this.read(w)
  }
  /** Both ways the same scale, whatever the shape of the frame. */
  private space(w: number, h: number): void {
    const { x0, x1, y0, y1 } = this.e, k = Math.min((w - 24) / (x1 - x0), (h - 24) / (y1 - y0))
    this.box = { l: (w - k * (x1 - x0)) / 2, t: (h - k * (y1 - y0)) / 2, w: k * (x1 - x0), h: k * (y1 - y0) }
  }
  private axes(w: number, h: number, p: Plot): void {
    const c = this.c, { x0, x1, y0, y1 } = this.e
    const top = Math.max(Math.abs(y0), Math.abs(y1)), n = Math.floor(Math.log10(top)), far = top < 1e-2 || top >= 1e5, k = far ? 10 ** n : 1
    const tick = (v: number) => String(Number((v / k).toPrecision(4))).replace('-', '−')
    const rows = ticks(y0, y1, 4)
    const l = Math.max(...rows.map((v) => c.measureText(tick(v)).width)) + 10
    this.box = { l, t: 22, w: w - l - 12, h: h - 22 - 34 }
    const { box } = this
    c.lineWidth = 1
    c.fillStyle = WORDS
    c.textBaseline = 'middle'
    c.textAlign = 'right'
    for (const v of rows) {
      const y = Math.round(this.y(v)) + 0.5
      c.strokeStyle = Math.abs(v) < (y1 - y0) * 1e-9 ? AXIS : HAIR
      c.beginPath(); c.moveTo(box.l, y); c.lineTo(box.l + box.w, y); c.stroke()
      c.fillText(tick(v), box.l - 7, y)
    }
    c.textBaseline = 'alphabetic'
    c.textAlign = 'center'
    for (const v of ticks(x0, x1, Math.max(3, Math.floor(box.w / 72)))) c.fillText(say(v), this.x(v), box.t + box.h + 15)
    c.textAlign = 'left'
    c.fillText(far ? `${p.y}（× ${power(n)}）` : p.y, 0, 11)
    c.textAlign = 'right'
    c.fillText(p.x, box.l + box.w, h - 4)
  }
  private line(l: Line, colour: string): void {
    const c = this.c
    c.fillStyle = c.strokeStyle = colour
    if (l.dots) {
      const few = l.at.length < 60, r = few ? 4 : 1.5
      for (const q of l.at) {
        c.beginPath(); c.arc(this.x(q[0]), this.y(q[1]), r, 0, 7); c.fill()
        if (few) { c.strokeStyle = INK; c.lineWidth = 2; c.stroke() }
      }
      return
    }
    c.lineWidth = this.p!.even ? 1.4 : 2
    c.lineJoin = c.lineCap = 'round'
    c.beginPath()
    l.at.forEach((q, i) => (i ? c.lineTo(this.x(q[0]), this.y(q[1])) : c.moveTo(this.x(q[0]), this.y(q[1]))))
    c.stroke()
  }
  /** What lies under the finger. */
  private read(w: number): void {
    const { c, p } = this
    if (!p) return
    const ring = (q: [number, number], i: number) => { c.beginPath(); c.arc(this.x(q[0]), this.y(q[1]), 4.5, 0, 7); c.fillStyle = COLOURS[i % COLOURS.length]!; c.strokeStyle = INK; c.lineWidth = 2; c.stroke(); c.fill() }
    const rows: { value: string; name: string; colour: string }[] = []
    let head = '', px = 0
    if (this.near) {
      const { q, line } = this.near
      ring(q, line)
      px = this.x(q[0])
      rows.push({ value: `${say(q[0])}，${say(q[1])}`, name: p.lines[line]!.name, colour: COLOURS[line % COLOURS.length]! })
    } else if (this.at >= 0) {
      const x = this.xs[this.at]!
      px = this.x(x)
      c.strokeStyle = AXIS
      c.lineWidth = 1
      c.beginPath(); c.moveTo(Math.round(px) + 0.5, this.box.t); c.lineTo(Math.round(px) + 0.5, this.box.t + this.box.h); c.stroke()
      head = `${p.x}  ${say(x)}`
      p.lines.forEach((l, i) => {
        const q = l.at.reduce<[number, number] | undefined>((b, q) => (!b || Math.abs(q[0] - x) < Math.abs(b[0] - x) ? q : b), undefined)
        if (!q || Math.abs(this.x(q[0]) - px) > 12) return
        ring(q, i)
        rows.push({ value: say(q[1]), name: l.name, colour: COLOURS[i % COLOURS.length]! })
      })
    }
    this.tip.style.opacity = rows.length ? '1' : '0'
    if (!rows.length) return
    this.tip.replaceChildren(...(head ? [Object.assign(document.createElement('p'), { textContent: head })] : []), ...rows.map((r) => {
      const d = document.createElement('p'), k = document.createElement('i'), b = document.createElement('b'), n = document.createElement('span')
      k.style.background = r.colour
      b.textContent = r.value
      n.textContent = r.name
      d.append(k, b, n)
      return d
    }))
    const tw = this.tip.offsetWidth
    this.tip.style.transform = `translate(${Math.max(0, Math.min(w - tw, px > w / 2 ? px - tw - 12 : px + 12))}px, 0)`
  }
}
