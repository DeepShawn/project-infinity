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
