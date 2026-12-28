import { expect, test } from '@playwright/test'
import { ReserveWatch } from '../src/reserve'
import { Game } from './game'

const MiB = 1024 * 1024

test('Wasm 线性内存持续增长才有下一次预警', async ({ browserName }) => {
  test.skip(browserName !== 'chromium', '测试采样逻辑')
  const meter = new ReserveWatch(true, 2)
  const check = (t: number, m: number) => meter.sample(t * 1000, m * MiB)
  expect([check(0, 97), check(0.9, 97), check(1, 97), check(2, 90)]).toEqual([false, false, false, false])
  expect([check(3, 96), check(4, 97), check(5, 98)]).toEqual([false, false, true])
  for (let s = 6; s < 600; s++) expect(check(s, 129)).toBe(false)
  expect([check(600, 130), check(601, 131), check(602, 142)]).toEqual([false, false, true])
  // In the absence of deviceMemory a warning should remain possible.
  const other = new ReserveWatch(true, 0)
  expect([0, 1, 2].map(t => other.sample(1000 * t, 161 * MiB))).toEqual([false, false, true])
})

type Status = { choice: number; tier: number; depth: number; warnings: number; limited: boolean; webs: number; submitted: number; scale: number }
type Watch = { infinity: { game: { stats(): string; memory_warning(): void; quality(i: number): void }; frames: number; memory(): number; page: { workerBytes: number } } }

test('注入内存警告后重建星空，保留手动档位与沙盒历史 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  const status = () => page.evaluate(() => JSON.parse((window as unknown as Watch).infinity.game.stats()) as Status)
  await expect.poll(async () => (await status()).webs).toBe(1)
  await expect.poll(() => page.evaluate(() => (window as unknown as Watch).infinity.page.workerBytes)).toBeGreaterThan(MiB)
  const [before, after] = await page.evaluate(() => {
    const { game } = (window as unknown as Watch).infinity
    const read = () => JSON.parse(game.stats()) as Status
    game.quality(2)
    const a = read()
    game.memory_warning()
    return [a, read()]
  })
  expect(before).toMatchObject({ choice: 2, tier: 2, depth: 6, limited: false, warnings: 0, webs: 1 })
  expect(after).toMatchObject({ choice: 2, tier: 0, depth: 2, limited: true, warnings: 1, webs: 0 })
  expect(after!.scale).toBeLessThanOrEqual(0.75)
  await expect.poll(async () => (await status()).webs).toBe(1)
  await expect.poll(async () => (await status()).submitted).toBeGreaterThan(after!.submitted)
  await g.tap('table')
  await g.reaches('sandbox')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(3)
  const pair = await page.evaluate(() => {
    const { game } = (window as unknown as Watch).infinity as Watch['infinity'] & {game: {peek(): string}}
    const first = game.peek()
    game.memory_warning()
    return [first, game.peek()]
  })
  expect(pair[1]).toBe(pair[0])
  expect(await status()).toMatchObject({ choice: 2, tier: 0, warnings: 2 })
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(Number(JSON.parse(pair[0]!).tick))
  g.clean()
})

test('持续卡顿时先减少场景像素，触控位置和个人选择保持不变 @gpu', async ({ page }, info) => {
  const g = await new Game(page, info).open()
  await expect.poll(() => page.evaluate(() =>
    (JSON.parse((window as unknown as Watch).infinity.game.stats()) as Status).webs
  )).toBe(1)
  await g.settle(1)
  const record = await page.evaluate(async () => {
    const client = (window as unknown as Watch).infinity as Watch['infinity'] & { onPicture?: () => void }
    const game = client.game
    const canvas = document.querySelector<HTMLCanvasElement>('#view')!
    const read = () => {
      const q = JSON.parse(game.stats()) as Status & { width: number; height: number; ms: number }
      return { ms: q.ms, width: q.width, height: q.height, scale: q.scale, submitted: q.submitted,
        tier: q.tier, choice: q.choice, pixels: [canvas.width, canvas.height], at: performance.now() }
    }
    const sample = [] as ReturnType<typeof read>[]
    const raf = window.requestAnimationFrame
    const before = client.onPicture
    let k = 0
    try {
      // Delay callbacks in real time in this isolated page. No replacement
      // timestamps, quality readings or synthetic frame submissions.
      window.requestAnimationFrame = callback => window.setTimeout(
        () => raf.call(window, callback), k++ % 2 ? 445 : 180)
      await new Promise<void>(resolve => {
        client.onPicture = () => {
          before?.()
          if (!sample.length) game.quality(0)
          sample.push(read())
          if (sample.length === 9) resolve()
        }
      })
    } finally {
      window.requestAnimationFrame = raf
      if (before) client.onPicture = before
      else delete client.onPicture
    }
    return sample
  })
  await info.attach('pressure.json', { body: JSON.stringify(record), contentType: 'application/json' })
  const original = record[0]!
  expect(original.scale).toBe(1)
  const changed = record.findIndex(s => s.scale < 1)
  expect(changed).toBeGreaterThanOrEqual(5)
  expect(changed).toBeLessThanOrEqual(7)
  const lower = record[changed]!
  expect(lower.width).toBeLessThan(original.width)
  expect(lower.height).toBeLessThan(original.height)
  expect(lower.ms).toBeGreaterThanOrEqual(100)
  expect(record.every(s => s.choice === 0 && s.tier === 0 && s.pixels.join() === original.pixels.join())).toBeTruthy()
  await g.tap('table')
  await g.reaches('sandbox')
  g.clean()
})

// Count real texture and top-level map requests. The wrappers keep no
// references to driver objects. The Vulkan experiment measures the bytes.
type Traffic = { sky: number[]; books: number; maps: number[]; ink: string[][] }
type Tracked = { atlasTraffic: Traffic }
function watchAtlas(webgpu: boolean) {
  const seen: Traffic = { sky: [], books: 0, maps: [], ink: [] }
  ;(window as unknown as Tracked).atlasTraffic = seen
  const record = (w: number, h: number, layers: number) => {
    if (layers === 6 && w === h && w > 1) seen.sky.push(w)
    if (layers === 24 && w === 384 && h === 192) {
      seen.books++
      seen.maps.push(0)
      seen.ink.push([])
    }
  }
  const upload = (w: number, h: number, layer: number, source: unknown, gl?: WebGL2RenderingContext) => {
    if (w !== 384 || h !== 192 || layer !== 1 || !seen.books) return
    seen.maps[seen.books - 1]++
    // WebGL may first initialise all 24 layers to zero. Only count a
    // non-uniform RGBA upload and fingerprint the whole surface.
    const len = w * h * 4
    let bytes: Uint8Array
    if (typeof source === 'number' && gl) {
      bytes = new Uint8Array(len)
      gl.getBufferSubData(gl.PIXEL_UNPACK_BUFFER, source, bytes)
    } else if (ArrayBuffer.isView(source) && source.byteLength >= len) {
      bytes = new Uint8Array(source.buffer, source.byteOffset, len)
    } else if (source instanceof ArrayBuffer && source.byteLength >= len) {
      bytes = new Uint8Array(source, 0, len)
    } else return
    let hash = 2166136261
    let different = false
    for (let i = 0; i < bytes.length; i++) {
      if (bytes[i] !== bytes[i & 3]) different = true
      hash = Math.imul(hash ^ bytes[i], 16777619)
    }
    if (different) seen.ink[seen.books - 1].push((hash >>> 0).toString(16).padStart(8, '0'))
  }
  if (webgpu) {
    type Size = { width: number; height: number; depthOrArrayLayers?: number } | number[]
    type Gpu = {
      GPUDevice: { prototype: { createTexture(d: { size: Size }): unknown } }
      GPUQueue: { prototype: { writeTexture(dest: unknown, data: unknown, layout: unknown, size: Size): void } }
    }
    const sizeOf = (s: Size): [number, number, number] => Array.isArray(s)
      ? [s[0], s[1], s[2] ?? 1] : [s.width, s.height, s.depthOrArrayLayers ?? 1]
    const gpu = window as unknown as Gpu
    const device = gpu.GPUDevice.prototype
    const queue = gpu.GPUQueue.prototype
    const alloc = device.createTexture, transmit = queue.writeTexture
    device.createTexture = function (d) {
      const texture = alloc.call(this, d)
      record(...sizeOf(d.size))
      return texture
    }
    queue.writeTexture = function (dest, data, layout, size) {
      transmit.call(this, dest, data, layout, size)
      upload(...sizeOf(size), data)
    }
  } else {
    const gl = WebGL2RenderingContext.prototype
    const cube = gl.texStorage2D, array = gl.texStorage3D, transmit = gl.texSubImage3D
    gl.texStorage2D = function (target, levels, format, w, h) {
      cube.call(this, target, levels, format, w, h)
      if (target === this.TEXTURE_CUBE_MAP) record(w, h, 6)
    }
    gl.texStorage3D = function (target, levels, format, w, h, n) {
      array.call(this, target, levels, format, w, h, n)
      if (target === this.TEXTURE_2D_ARRAY) record(w, h, n)
    }
    gl.texSubImage3D = function (this: WebGL2RenderingContext, ...args: unknown[]) {
      Reflect.apply(transmit, this, args)
      if (args[0] === this.TEXTURE_2D_ARRAY && args[1] === 0) upload(Number(args[5]), Number(args[6]), Number(args[7]), args[10], this)
    }
  }
}

test('天幕与地表贴图 · 内存警告回收两组纹理，暂停时按较低档位重建 @gpu', async ({ page }, info) => {
  type Atlas = Status & { skySide: number; chartLayers: number }
  await page.addInitScript(watchAtlas, info.project.name.includes('webgpu'))
  const g = await new Game(page,info).open()
  const stats = () => page.evaluate(() => JSON.parse((window as unknown as Watch).infinity.game.stats()) as Atlas)
  await page.evaluate(() => (window as unknown as Watch).infinity.game.quality(1))
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:5')
  await expect.poll(async () => (await g.peek()).scene).toBe('moon')
  await g.tap('lever')
  await expect.poll(async () => (await g.peek()).lever).toBe(0)
  // The input can be processed after the collision, particularly when
  // compiling shaders. Use the real timeline to fix the exposure at day zero.
  const rewind = async () => {
    const bar = await g.spot('time')
    const x = bar.x + 4, y = bar.y + bar.h / 2
    const client = info.project.use.browserName === 'webkit' ? null : await page.context().newCDPSession(page)
    if (client) await client.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{x, y, id:1}] })
    else { await page.mouse.move(x, y); await page.mouse.down() }
    try {
      await expect.poll(() => g.peek()).toMatchObject({ scene:'moon', tick:0, lever:0, bodies:3, dust:0 })
    } finally {
      if (client) {
        await client.send('Input.dispatchTouchEvent', { type:'touchEnd', touchPoints:[] })
        await client.detach()
      } else await page.mouse.up()
    }
    return g.peek()
  }
  await rewind()
  await expect.poll(stats).toMatchObject({ choice: 1, tier: 1, skySide: 512, chartLayers: 24 })
  const traffic = () => page.evaluate(() => (window as unknown as Tracked).atlasTraffic)
  // Both the ocean world and the incoming rock may finish first.
  // Their content must survive both drops, in either arrival order.
  const prints = async () => ((await traffic()).ink.at(-1) ?? []).slice().sort()
  await expect.poll(async () => new Set(await prints()).size).toBe(2)
  const pair = await prints()
  const paused = await g.peek()
  // No frame (nor any worker completion) can intervene within this turn.
  const [before, empty] = await page.evaluate(() => {
    const game = (window as unknown as Watch).infinity.game
    const snapshot = () => JSON.parse(game.stats()) as Atlas
    const held = snapshot()
    game.memory_warning()
    return [held, snapshot()] as const
  })
  expect(before).toMatchObject({ skySide: 512, chartLayers: 24 })
  expect(empty).toMatchObject({ choice: 1, tier: 0, skySide: 0, chartLayers: 0, submitted: before.submitted })
  await expect.poll(stats).toMatchObject({ skySide: 256, chartLayers: 24 })
  const rebuilt = await stats()
  expect(rebuilt.submitted).toBeGreaterThan(before.submitted)
  expect(await g.peek()).toMatchObject({ tick: paused.tick, hash: paused.hash, lever: 0, scene: 'moon' })
  await expect.poll(prints).toEqual(pair)
  const pass = await traffic()
  expect(pass.sky).toContain(512)
  expect(pass.books).toBeGreaterThanOrEqual(2)
  expect(pass.sky.at(-1)).toBe(256)
  expect(pass.maps.slice(-2).every(n => n > 0)).toBeTruthy()
  // The rock is destroyed at impact. Its old layer may still be cached
  // until a warning. Regenerating it while the body is absent would hide
  // a stale reference. Reversing time must bring that surface back.
  let impact: Awaited<ReturnType<Game['peek']>> | undefined
  if (info.project.name === 'phone-webgl') {
    await g.tap('lever')
    await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(295)
    await g.tap('lever')
    await expect.poll(async () => (await g.peek()).lever).toBe(0)
    impact = await g.peek()
    expect(Number(impact.dust)).toBeGreaterThan(0)
    await g.capture('after-impact')
  }
  // Repeating the warning before the GPU can submit anything should
  // allocate nothing. Afterwards a fresh array must be populated again.
  const repeated = await page.evaluate(() => {
    const game = (window as unknown as Watch).infinity.game
    game.memory_warning()
    game.memory_warning()
    return { state: JSON.parse(game.stats()), traffic: (window as unknown as Tracked).atlasTraffic }
  })
  expect(repeated.state).toMatchObject({ skySide: 0, chartLayers: 0, warnings: before.warnings + 3 })
  expect(repeated.traffic.books).toBe(pass.books)
  let remnant: Traffic | undefined
  if (impact) {
    await expect.poll(async () => (await traffic()).ink[pass.books]?.length ?? 0).toBe(1)
    await g.settle(0.18)
    remnant = await traffic()
    expect(remnant.ink[pass.books]).toHaveLength(1)
    expect(pair).toContain(remnant.ink[pass.books][0])
    expect(await g.peek()).toMatchObject({tick:impact.tick, hash:impact.hash, lever:0, dust:impact.dust})
    expect(await rewind()).toMatchObject({tick:0, hash:paused.hash, end:impact.tick})
  }
  await expect.poll(async () => ((await traffic()).ink[pass.books] ?? []).slice().sort()).toEqual(pair)
  const last = await traffic()
  expect(last.books).toBe(pass.books + 1)
  expect(last.sky).toEqual([...pass.sky, 256])
  expect(await g.peek()).toMatchObject({ tick: paused.tick, hash: paused.hash, lever: 0, scene: 'moon' })
  console.log('Atlas requests', JSON.stringify({ pass, impact, remnant, last, tick:paused.tick, hash:paused.hash }))
  await info.attach('atlas.json', { body: JSON.stringify({before, empty, rebuilt, paused, pass, impact, remnant, repeated, last}), contentType: 'application/json' })
  await g.capture('recovered-moon')
  await g.tap('lever')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(Number(paused.tick))
  g.clean()
})
