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
