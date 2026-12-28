import { expect, test } from '@playwright/test'
import { Game } from './game'

// Two released cards which actually open different guests. Replaying a
// delayed selection after the new one would push a guest on top of a guest.
const reef = Buffer.from('4oieVwGvH9NVIAoBUkVFRhoBAACABwIACgEFXgOeA_8', 'base64url')
const axiom = Buffer.from('4oieVwE8NIXeCwsBQVhJTwUBFQAaAA', 'base64url')
type Hooks = {
  intake: {
    release?: () => void
    blocks: number[]
    events: [string, boolean][]
    discarded: number
    parts: [number,number][]
  }
  infinity: { game: {
    file_part(b: Uint8Array): boolean
    discard_file(): void
    memory_warning(): void
    handles_back(): boolean
    end_file(name: string, ok: boolean): void
  } }
}

async function observe(g: Game) {
  const page = g.page
  await g.tap('inbox')
  await page.evaluate(() => {
    const w = window as unknown as Hooks
    const probe: Hooks['intake'] = w.intake = { blocks: [], events: [], discarded: 0, parts: [] }
    const game = w.infinity.game
    const push = game.file_part.bind(game), end = game.end_file.bind(game), drop = game.discard_file.bind(game)
    game.file_part = bytes => { probe.blocks.push(bytes.length); return push(bytes) }
    game.end_file = (name, ok) => { probe.events.push([name, ok]); end(name, ok) }
    game.discard_file = () => { probe.discarded++; drop() }
    const slice = File.prototype.slice
    File.prototype.slice = function(a, b, type) {
      const result = slice.call(this, a, b, type)
      probe.parts.push([a ?? 0,b ?? this.size])
      if (this.name === 'old.infinity' || (this.name === 'slow.infinity' && a)) {
        const read = result.arrayBuffer.bind(result)
        result.arrayBuffer = async () => {
          const block = await read()
          await new Promise<void>(resolve => { probe.release = resolve })
          return block
        }
      }
      if (this.name === 'broken.infinity' && a) {
        result.arrayBuffer = async () => { throw new DOMException('test', 'NotReadableError') }
      }
      return result
    }
  })
  const choose = async (name: string, buffer: Buffer) => {
    const picker = page.waitForEvent('filechooser')
    await g.tap('open-file')
    await (await picker).setFiles({ name, mimeType: 'application/octet-stream', buffer })
  }
  const trace = () => page.evaluate(() => {
    const { blocks, events, parts, discarded } = (window as unknown as Hooks).intake
    return { blocks, events, parts, discarded }
  })
  const wait = () => page.waitForFunction(() => !!(window as unknown as Hooks).intake.release)
  const finish = () => page.evaluate(() => {
    const q = (window as unknown as Hooks).intake
    q.release!()
    q.release = undefined
  })
  return { choose, trace, wait, finish }
}

test('来信 · 分块中断后重选，迟到的第一封信不会盖住第二封', async ({page}, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  const {choose, trace, wait, finish} = await observe(g)
  await choose('broken.infinity', Buffer.alloc(256 * 1024 + 37))
  await expect.poll(trace).toMatchObject({ blocks: [262144], events: [['broken.infinity', false]] })
  expect(await g.screen()).toBe('home')
  await choose('old.infinity', reef)
  await wait()
  await choose('current.infinity', axiom)
  await g.reaches('axiom')
  await expect.poll(() => g.peek()).toMatchObject({ mode: 'guest', point: 21, witness: 21 })
  await finish()
  await g.settle(.25)
  expect(await trace()).toMatchObject({
    blocks: [262144, 22], events: [['broken.infinity', false], ['current.infinity', true]],
  })
  expect(await g.screen()).toBe('axiom')
  await g.capture('fresh-card')
  g.clean()
})

test('来信 · 读取进度来自实际分块，关闭、重开和返回键不会收到旧文件 @layout @gpu', async ({page}, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  const {choose, trace, wait, finish} = await observe(g)
  const guarded = () => page.evaluate(() => (window as unknown as Hooks).infinity.game.handles_back())
  const block = 256 * 1024
  await choose('slow.infinity', Buffer.alloc(block * 4))
  await wait()
  await g.settle(.1)
  expect(await trace()).toEqual({ blocks:[block], events:[], parts:[[0,block],[block,2*block]], discarded:0 })
  expect(await guarded()).toBe(true)
  await g.capture('one-quarter')
  await g.tap('close-inbox')
  await expect.poll(guarded).toBe(false)
  await expect.poll(trace).toMatchObject({ discarded:1 })
  await g.tap('inbox')
  await expect.poll(guarded).toBe(true)
  await finish()
  await g.settle(.15)
  expect(await trace()).toEqual({ blocks:[block], events:[], parts:[[0,block],[block,2*block]], discarded:1 })
  // A complete and valid card, paused just before delivery. "home" is
  // unchanged while the inbox is closed or open.
  await choose('old.infinity', reef)
  await wait()
  await page.evaluate(() => history.back())
  await expect.poll(guarded).toBe(false)
  await expect.poll(trace).toMatchObject({ discarded:2 })
  await g.tap('inbox')
  await expect.poll(guarded).toBe(true)
  await finish()
  await g.settle(.15)
  expect(await trace()).toMatchObject({ blocks:[block], events:[], discarded:2 })
  expect(await g.screen()).toBe('home')
  await g.capture('reopened')
  g.clean()
})

test('来信 · 内存告警后释放半份来信，再次选择可以正常交付', async ({page}, info) => {
  test.slow()
  const g = await new Game(page, info).open()
  const {choose, trace, wait, finish} = await observe(g)
  await choose('slow.infinity', Buffer.alloc(512 * 1024))
  await wait()
  await page.evaluate(() => (window as unknown as Hooks).infinity.game.memory_warning())
  await expect.poll(trace).toMatchObject({ discarded:1 })
  await finish()
  await g.settle(.15)
  expect(await trace()).toMatchObject({ blocks:[262144], events:[], discarded:1 })
  await choose('current.infinity', axiom)
  await g.reaches('axiom')
  expect(await trace()).toMatchObject({ blocks:[262144,22], events:[['current.infinity',true]] })
  await expect.poll(() => g.peek()).toMatchObject({ mode:'guest', point:21, witness:21 })
  g.clean()
})
