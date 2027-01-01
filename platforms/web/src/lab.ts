/** The laboratory: runs the experiments of the engine and shows what comes out. */
import { engineModule } from './engine-module'
import { Film, Stopped, type Pace, type View } from './film'
import { COLOURS, Chart, type Plot } from './plot'
import { type Finding, probe } from './probe'

declare const __BUILD__: string
type Trial = { id: string; group: string; name: string; about: string }
type Bench = { id: string; name: string; unit: string; scale: number }
type Outcome = { id: string; ok: boolean; same: boolean | null; hash: string; facts: [string, string][]; plot: Plot | null }
type Answer = { id: number; ms?: number; out?: unknown; error?: string }

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
const make = <K extends keyof HTMLElementTagNameMap>(tag: K, cls = '', text = ''): HTMLElementTagNameMap[K] => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e }
const query = new URLSearchParams(location.search)
/** Tests look at everything too, but not for as long. */
const HASTE = query.has('quick') ? 0.12 : 1
const TIERS = ['省电', '标准', '精致', '极限']
const DIGITS = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九', '十']
const count = (n: number) => (n <= 10 ? DIGITS[n]! : n < 20 ? `十${DIGITS[n - 10]}` : `${DIGITS[Math.floor(n / 10)]}十${n % 10 ? DIGITS[n % 10] : ''}`)
const brief = (v: number) => (v >= 100 ? v.toFixed(0) : v >= 10 ? v.toFixed(1) : v.toFixed(2))

// ---- the engine, on a thread of its own ------------------------------------------------------------

const worker = new Worker(new URL('./labwork.ts', import.meta.url), { type: 'module', name: 'lab' })
const waiting = new Map<number, (a: Answer) => void>()
let orders = 0
worker.onmessage = ({ data }: MessageEvent<Answer>) => { waiting.get(data.id)?.(data); waiting.delete(data.id) }
const ask = (o: object, id = ++orders) => new Promise<Answer>((ok, no) => { worker.onerror = (e) => no(new Error(e.message || '后台线程没有回应')); waiting.set(id, ok); worker.postMessage({ id, ...o }) })
async function engine(): Promise<{ trials: Trial[]; benches: Bench[]; views: View[] }> {
  const module = await engineModule()
  return JSON.parse((await ask({ module }, 0)).out as string)
}

// ---- experiments -----------------------------------------------------------------------------------------

class Plate {
  readonly box = make('article', 'plate')
  private readonly ms = make('span', 'ms')
  private readonly figure = make('figure')
  private readonly facts = make('dl', 'facts')
  private readonly print = make('code')
  private readonly state = make('span', 'state', '等候')
  private readonly data = make('details')
  private chart: Chart | undefined
  outcome: Outcome | undefined
  constructor(readonly t: Trial, n: number) {
    const head = make('header')
    head.append(make('span', 'no', `图${count(n)}`), make('h3', '', t.name), this.ms)
    const foot = make('footer')
    foot.append(this.print, this.state)
    this.box.id = `t-${t.id}`
    this.box.dataset.state = 'wait'
    this.box.append(head, make('p', 'about', t.about), this.figure, this.facts, this.data, foot)
    this.data.hidden = true
    this.data.append(make('summary', '', '看数据'))
    this.data.ontoggle = () => { if (this.data.open && this.data.childElementCount === 1) this.data.append(this.table()) }
  }
  private table(): HTMLElement {
    const box = make('div', 'scroll'), t = make('table'), p = this.outcome!.plot!
    const row = (cells: string[], tag: 'th' | 'td') => { const r = make('tr'); r.append(...cells.map((c) => make(tag, '', c))); return r }
    t.append(row(['', p.x, p.y], 'th'), ...p.lines.flatMap((l) => l.at.slice(0, 240).map((q) => row([l.name, String(Number(q[0].toPrecision(5))), String(Number(q[1].toPrecision(5)))], 'td'))))
    box.append(t)
    return box
  }
  async run(): Promise<boolean> {
    this.box.dataset.state = 'run'
    this.state.textContent = '正在计算'
    const a = await ask({ run: this.t.id })
    if (a.error) { this.box.dataset.state = 'bad'; this.state.textContent = `没能做完：${a.error}`; return false }
    const o: Outcome = JSON.parse(a.out as string)
    this.outcome = o
    this.ms.textContent = `${brief(a.ms!)} 毫秒`
    this.facts.replaceChildren(...o.facts.map(([k, v]) => { const d = make('div'); d.append(make('dt', '', k), make('dd', '', v)); return d }))
    this.print.textContent = o.hash.replace(/(.{4})(?=.)/g, '$1 ')
    const good = o.ok && o.same === true
    this.box.dataset.state = good ? 'good' : 'bad'
    this.state.textContent = !o.ok ? '没有成立' : o.same === null ? '成立，等待原生指纹核验' : o.same === false ? '成立，但指纹与原生不同' : '成立，指纹与原生相同'
    if (o.plot) {
      if (!this.chart) {
        const c = make('canvas')
        this.figure.classList.toggle('space', o.plot.even)
        this.figure.append(c)
        this.chart = new Chart(c, `${this.t.name}：${o.facts.map((f) => f.join(' ')).join('；')}`)
        if (o.plot.lines.length > 1) {
          const keys = make('ul', 'keys')
          keys.append(...o.plot.lines.map((l, i) => { const li = make('li'), k = make('i', l.dots ? 'dot' : ''); k.style.background = COLOURS[i % COLOURS.length]!; li.append(k, l.name); return li }))
          this.figure.after(keys)
        }
        this.data.hidden = false
      }
      this.chart.show(o.plot)
    }
    return good
  }
}
let plates: Plate[] = []
function lay(trials: Trial[]): void {
  const main = $('plates'), ways = $('ways')
  let group = '', grid: HTMLElement | undefined
  for (const [i, t] of trials.entries()) {
    if (t.group !== group) {
      group = t.group
      const s = make('section'), h = make('h2', '', group), a = make('a', '', group)
      s.id = `g-${i}`
      a.href = `#g-${i}`
      grid = make('div', 'plates')
      s.append(h, grid)
      main.append(s)
      ways.append(a)
    }
    const p = new Plate(t, i + 1)
    plates.push(p)
    grid!.append(p.box)
  }
  for (const [id, name] of [['speed', '速度'], ['film', '画面'], ['device', '设备'], ['report', '报告']]) { const a = make('a', '', name); a.href = `#${id}`; ways.append(a) }
}
async function experiments(): Promise<void> {
  const arc = $('arc') as unknown as SVGCircleElement
  document.body.classList.add('busy')
  $('again').hidden = true
  let good = 0
  for (const [i, p] of plates.entries()) {
    $('score').textContent = `正在做第 ${i + 1} 个实验，共 ${plates.length} 个`
    if (await p.run()) good++
    arc.style.strokeDashoffset = String(1 - (i + 1) / plates.length)
  }
  $('score').textContent = good === plates.length ? `${good} 个实验全部成立，指纹与原生逐位相同` : `${plates.length} 个实验，${plates.length - good} 个没有通过`
  document.body.classList.remove('busy')
  $('again').hidden = false
  report()
}

// ---- speed ---------------------------------------------------------------------------------------------------

const speeds = new Map<string, number>()
async function measure(benches: Bench[]): Promise<void> {
  const b = $<HTMLButtonElement>('measure')
  b.disabled = true
  const list = $('speeds')
  list.replaceChildren()
  for (const x of benches) {
    const d = make('div'), v = make('dd', '', '…')
    d.append(make('dt', '', x.name), v)
    list.append(d)
    const a = await ask({ measure: x.id, time: 700 * HASTE })
    if (a.error) { v.textContent = '没能测出来'; continue }
    speeds.set(x.id, a.out as number)
    v.replaceChildren(brief(a.out as number), make('small', '', x.unit))
  }
  b.disabled = false
  b.textContent = '再测一次'
  report()
}

// ---- pictures ----------------------------------------------------------------------------------------------------

const paces = new Map<string, Pace>()
let film: Film | undefined, gpu = 'webgl', drawn = ''
type Run = {
  kind: 'roll' | 'endurance'
  requestedMinutes?: number
  state: 'running' | 'complete' | 'stopped' | 'hidden' | 'error'
  detail: string
  elapsed: number
}
const sessions: Partial<Record<Run['kind'], Run>> = {}
const labels = { running: '进行中', complete: '完成', stopped: '已手动停止', hidden: '离开前台，已中止', error: '中断' }
/** Shows the game over the whole screen while something is watched. */
async function show(f: (m: Film) => Promise<void>, minutes?: number): Promise<void> {
  if (film) return
  const stage = $('stage')
  const from = performance.now()
  const session: Run = { kind: minutes ? 'endurance' : 'roll', state: 'running', detail: '', elapsed: 0 }
  if (minutes) session.requestedMinutes = minutes
  sessions[session.kind] = session
  stage.hidden = false
  const current = new Film($('screen'))
  film = current
  const foreground = () => {
    if (document.hidden && !current.stopped) { session.state = 'hidden'; current.close() }
  }
  // Cover loading, warm-up and scene changes too. Never resume a half-observed interval.
  document.addEventListener('visibilitychange', foreground)
  foreground()
  let lock: WakeLockSentinel | undefined
  void navigator.wakeLock?.request('screen').then((v) => {
    if (current.stopped) void v.release()
    else lock = v
  }).catch(() => undefined)
  try {
    if (!current.stopped) await f(current)
    if (!current.stopped) session.state = 'complete'
  } catch (e) {
    if (!(e instanceof Stopped) && !current.stopped) {
      session.state = 'error'
      session.detail = e instanceof Error ? e.message : String(e)
      console.error(e)
    }
  } finally {
    if (session.state === 'running') session.state = 'stopped'
    session.elapsed = performance.now() - from
    document.removeEventListener('visibilitychange', foreground)
    void lock?.release()
    current.close()
    film = undefined
    stage.hidden = true
    report()
  }
}
function copySize(p: Pace): string {
  return (p.lensBytes / 1048576).toFixed(2) + ' MiB'
}
function paceTable(views: View[]): void {
  const t = $('pace'), head = make('tr')
  head.append(make('th', '', '每秒几张'), ...TIERS.map((n) => make('th', '', n)))
  t.replaceChildren(head, ...views.map((v, i) => {
    const r = make('tr')
    r.append(make('td', '', v.name), ...TIERS.map((_, k) => { const p = paces.get(`${i} ${k}`), d = make('td', '', p ? p.fps.toFixed(p.fps < 10 ? 1 : 0) : '—'); if (p) d.append(make('small', '', `P95 ${p.slow.toFixed(0)} 毫秒`)); if (p?.backend==='Canvas2D') d.append(make('small','','纸上星海 · 省电')); if (p?.terrain) d.append(make('small', '', `地块 ${p.terrainDrawn}/${p.terrain}`)); if (p?.pieceLimit) d.append(make('small', '', `分区 ${p.pieces}/${p.pieceLimit}`)); if (p?.lensBytes) d.append(make('small', '', '透镜 ' + copySize(p))); return d }))
    return r
  }))
}
const roll = (views: View[]) => show(async (m) => {
  const wanted = [...document.querySelectorAll<HTMLInputElement>('#choose input[type=checkbox]')].flatMap((c, i) => (c.checked ? [i] : []))
  if (!wanted.length) throw new Error('请先选择画质')
  paces.clear()
  paceTable(views)
  for (const k of wanted) for (const [i, v] of views.entries()) {
    $('caption').textContent = `${TIERS[k]} · ${v.name}`
    await m.play(v, k, gpu)
    // The ground needs a moment until all of it has grown.
    const p = await m.watch((v.screen === 'explore' ? 5000 : 2200) * HASTE, 3500 * HASTE)
    const s = m.stats()
    drawn = `${s.backend} · ${s.gpu}`
    paces.set(`${i} ${k}`, p)
    paceTable(views)
  }
})
type Mark = Pace & { minute: number; view: string }
let marks: Mark[] = []
let line: Chart | undefined
const endure = (views: View[], minutes: number) => show(async (m) => {
  marks = []
  document.querySelector<HTMLElement>('.long')!.hidden = true
  $('wear').textContent = ''
  report()
  await m.play(views[0]!, gpu === 'paper' ? 0 : 1, gpu)
  const from = performance.now(), end = from + minutes * 60_000 * HASTE
  for (let i = 1; performance.now() < end; i++) {
    const v = views[i % views.length]!
    $('caption').textContent = `耐久 · ${v.name} · 还有 ${Math.ceil((end - performance.now()) / 60_000)} 分钟`
    await m.go(v)
    const p = await m.watch(3000 * HASTE, 12_000 * HASTE)
    marks.push({ minute: (performance.now() - from) / 60_000, view: v.name, ...p })
    wear()
    report()
  }
}, minutes)
function wear(): void {
  const f = document.querySelector<HTMLElement>('.long')!
  f.hidden = false
  line ??= new Chart($('long') as unknown as HTMLCanvasElement, '耐久：每秒几张')
  line.show({ x: '分钟', y: '每秒几张', even: false, lines: [{ name: '每秒几张', dots: false, at: marks.map((k) => [k.minute, k.fps]) }] })
  // Compare like with like. A forest can cost far more than empty sky.
  const mb = (x: number) => (x / 1024 / 1024).toFixed(1)
  const trend = views.flatMap((v) => {
    const a = marks.filter((m) => m.view === v.name)
    return a.length ? [v.name + ' ' + a[0]!.fps.toFixed(1) + ' → ' + a.at(-1)!.fps.toFixed(1)] : []
  })
  $('wear').textContent = [
    marks.length + ' 次停留。首次与最近的每秒画面数',
    trend.join('，') + '。',
    '最长未提交画面的时间为 ' + Math.round(Math.max(...marks.map(m => m.stall))) + ' 毫秒（计入首尾等待）。',
    'Wasm 分配 ' + mb(marks[0]!.memory) + ' → ' + mb(marks.at(-1)!.memory) + ' MiB。',
    '停留末帧的透镜副本最大为 ' + Math.max(...marks.map(m => m.lensBytes / 1048576)).toFixed(2) + ' MiB，只计纹理像素。',
    '内存预警 ' + marks.at(-1)!.warnings + ' 次。',
  ].join(' ')
}

// ---- the report ---------------------------------------------------------------------------------------------------------

let findings: Finding[] = [], benches: Bench[] = [], views: View[] = []
function report(): void {
  const done = plates.filter((p) => p.outcome), good = done.filter((p) => p.outcome!.ok).length, same = done.filter((p) => p.outcome!.same).length
  const l = [`掌中无限 · 设备报告 · ${new Date().toISOString().slice(0, 10)} · 版本 ${__BUILD__}`, `浏览器：${navigator.userAgent}`, ...findings.map((f) => `${f.name}：${f.value}`), `实验：${good}/${plates.length} 成立，${same}/${plates.length} 与原生逐位相同`]
  if (HASTE < 1) l.push('快速功能检查，采样时长缩短，不能作为日常性能基准。')
  for (const run of Object.values(sessions)) {
    const what = run.kind === 'roll' ? '放映' : `耐久（计划 ${run.requestedMinutes} 分钟）`
    l.push(`${what} · ${labels[run.state]}${run.elapsed ? ' · ' + (run.elapsed / 1000).toFixed(1) + ' 秒' : ''}${run.detail ? ' · ' + run.detail : ''}`)
  }
  const odd = done.filter((p) => !p.outcome!.ok || p.outcome!.same !== true)
  if (odd.length) l.push(`没有通过：${odd.map((p) => `${p.t.id} ${p.outcome!.hash}`).join('，')}`)
  if (speeds.size) l.push(`速度：${benches.filter((b) => speeds.has(b.id)).map((b) => `${b.name} ${brief(speeds.get(b.id)!)} ${b.unit}`).join('；')}`)
  if (paces.size) l.push(`画面（${drawn}）：`, ...views.map((v, i) => `  ${v.name}：${TIERS.flatMap((n, k) => { const p = paces.get(`${i} ${k}`); return p ? [`${n} ${p.fps.toFixed(1)}（${p.backend}，实测${TIERS[p.tier]}）`] : [] }).join(' / ')}`))
  for (const [i, v] of views.entries()) for (const [k, label] of TIERS.entries()) {
    const p = paces.get(`${i} ${k}`)
    if (p?.lensBytes) {
      const use = p.lensIdle ? '已闲置 ' + p.lensIdle + ' 帧' : '使用中'
      l.push(v.name + ' · ' + label + ' · 末帧透镜副本 ' + copySize(p) + '（' + p.lensWidth + ' × ' + p.lensHeight + '），' + use + '。只计纹理像素。')
    }
    if (p?.terrain) {
      const index = p.backend==='Canvas2D' ? '按距离选网格步长' : `提交 ${p.terrainIndices} 个地形索引`
      l.push(`${v.name} · ${label} · 末帧从 ${p.terrain} 块候选地形中提交 ${p.terrainDrawn} 块。分区保留 ${p.pieces}/${p.pieceLimit}，${index}。`)
    }
  }
  if (marks.length) l.push(`耐久 ${marks.at(-1)!.minute.toFixed(1)} 分钟：${$('wear').textContent}`)
  $('words').textContent = l.join('\n')
  Object.assign(window, { lab: { outcomes: plates.map((p) => p.outcome), speeds: Object.fromEntries(speeds), paces: Object.fromEntries(paces), marks, done: done.length === plates.length } })
}

async function start(): Promise<void> {
  if ('serviceWorker' in navigator && (location.hostname !== 'localhost' || query.has('sw'))) navigator.serviceWorker.register('./sw.js').catch((e: unknown) => console.warn('无法离线保存', e))
  const all = await engine()
  benches = all.benches
  views = all.views
  lay(all.trials)
  paceTable(views)
  const choose = $('choose')
  choose.append(...TIERS.map((n, i) => { const l = make('label'), c = make('input'); c.type = 'checkbox'; c.checked = i < 3; l.append(c, n); return l }))
  $('measure').onclick = () => void measure(benches)
  $('roll').onclick = () => void roll(views)
  $('stop').onclick = () => film?.close()
  $('again').onclick = () => void experiments()
  for (const b of document.querySelectorAll<HTMLButtonElement>('[data-minutes]')) b.onclick = () => void endure(views, Number(b.dataset.minutes))
  $('export').onclick = () => {
    const payload = {
      schema: 'infinity-lab/1', build: __BUILD__, at: new Date().toISOString(),
      quick: HASTE < 1, viewport: [innerWidth, innerHeight, devicePixelRatio], browser: navigator.userAgent,
      findings, trials: plates.map((p) => p.outcome && { id: p.outcome.id, ok: p.outcome.ok, same: p.outcome.same, hash: p.outcome.hash }),
      speeds: Object.fromEntries(speeds), views: views.map((v) => v.name), tiers: TIERS,
      paces: Object.fromEntries(paces), marks, sessions,
    }
    const link = make('a')
    link.href = URL.createObjectURL(new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' }))
    link.download = 'infinity-lab-' + __BUILD__ + '.json'
    document.body.append(link)
    link.click()
    link.remove()
    setTimeout(() => URL.revokeObjectURL(link.href), 30_000)
  }
  $('copy').onclick = () => {
    const words = $('words'), b = $('copy'), said = b.textContent
    const mark = (t: string) => { b.textContent = t; setTimeout(() => { b.textContent = said }, 1800) }
    const choose = () => { getSelection()?.selectAllChildren(words); mark('已选中，请复制') }
    if (navigator.clipboard) navigator.clipboard.writeText(words.textContent).then(() => mark('已复制'), choose); else choose()
  }
  const facts = probe().then((f) => {
    findings = f
    $('facts').replaceChildren(...f.map((x) => { const d = make('div'); d.append(make('dt', '', x.name), make('dd', '', x.value)); return d }))
    // Only request a CPU test for the low tier. A hardware tier is
    // still a request: record the actual adapter and tier on every result.
    const accel = f.slice(0,2).some(x => x.good)
    const hardware = make('input')
    hardware.type = 'checkbox'
    hardware.className = 'gpu'
    hardware.checked = !!f[0]!.good && query.get('gpu') !== 'webgl'
    if (f[0]!.good && f[1]!.good) {
      const pick=make('label')
      pick.className='choose-one'
      pick.append(hardware, '用 WebGPU')
      choose.after(pick)
    }
    const manual=make('label'), cpu=make('input')
    manual.className='choose-one'
    cpu.type='checkbox'
    cpu.id='paper'
    manual.append(cpu,'纸上星海 · 只测省电档')
    choose.after(manual)
    cpu.checked = !accel || query.get('gpu')==='paper'
    cpu.disabled = !accel
    const tiers=Array.from(choose.querySelectorAll('input'))
    let held:boolean[]=[]
    const change=()=>{
      gpu=cpu.checked?'paper':hardware.checked?'webgpu':'webgl'
      hardware.disabled=cpu.checked
      if(cpu.checked && held.length===0) held=tiers.map(c=>c.checked)
      tiers.forEach((c,i)=>{
        c.disabled=cpu.checked
        if(cpu.checked)c.checked=i===0
        else if(held.length)c.checked=!!held[i]
      })
      if(!cpu.checked)held=[]
    }
    cpu.onchange=hardware.onchange=change
    change()
  })
  await facts
  await experiments()
}
start().catch((e: unknown) => { console.error(e); $('score').textContent = `引擎没能展开：${e instanceof Error ? e.message : String(e)}` })
