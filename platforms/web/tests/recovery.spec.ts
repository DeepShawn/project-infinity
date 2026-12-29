import { expect, test, type Page } from '@playwright/test'
import { Game } from './game'

type Live = { infinity: { frames: number; store: { settled(): Promise<boolean>; set(key: string, value?: Uint8Array): void; get(key: string): Uint8Array | undefined } } }

test.use({ viewport: { width: 300, height: 540 } })

test('前台失去 WebGL 设备后，重建沙盒并接着演算', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '在 Chromium 上用 WEBGL_lose_context 主动回收上下文')
  test.slow()
  const g = await new Game(page, info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:2')
  await expect.poll(async () => (await g.peek()).scene).toBe('eight')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(40)
  const before = await g.peek()
  const next = page.waitForEvent('load')
  await page.evaluate(() => {
    const ext = document.querySelector<HTMLCanvasElement>('#view')!.getContext('webgl2')?.getExtension('WEBGL_lose_context')
    if (!ext) throw new Error('缺少 WEBGL_lose_context')
    ext.loseContext()
  })
  await next
  await page.waitForFunction(() => ((window as unknown as Live).infinity?.frames ?? 0) > 2)
  await g.reaches('sandbox')
  // Loading a world intentionally stops the clock. Browser timing alone
  // must not decide whether we pass: verify the saved instant, then play.
  const paused = await g.peek()
  expect(paused).toMatchObject({ scene: 'eight', bodies: 3, lines: before.lines, active: before.active, lever: 0 })
  expect(Number(paused.tick)).toBeGreaterThanOrEqual(Number(before.tick))
  await g.spot('lever')
  expect((await g.peek()).tick).toBe(paused.tick)
  await g.tap('lever')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(Number(paused.tick))
  expect(await page.evaluate(() => sessionStorage.getItem('losses'))).toBe('1')
  g.clean()
})

async function lockDatabase(hold: Page) {
  // Keep a real write transaction open. The cursor must wait for its commit.
  await hold.goto('./manifest.webmanifest')
  await hold.evaluate(() => new Promise<void>((resolve, reject) => {
    const open = indexedDB.open('project-infinity', 1)
    open.onupgradeneeded = () => { open.result.createObjectStore('kv') }
    open.onerror = () => reject(open.error)
    open.onsuccess = () => {
      const tx = open.result.transaction('kv', 'readwrite')
      const kv = tx.objectStore('kv')
      kv.put(Uint8Array.of(1), 'edit')
      kv.put(Uint8Array.of(2), 'forget')
      kv.put(Uint8Array.of(3), 'keep')
      const lock = window as unknown as { held: boolean }
      lock.held = true
      const until = Date.now() + 120_000
      const block = () => {
        if (lock.held && Date.now() < until) kv.get('keep').onsuccess = block
        else open.result.close()
      }
      block()
      resolve()
    }
  }))
}

async function release(hold: Page) {
  await hold.evaluate(() => { (window as unknown as { held: boolean }).held = false })
}

test('数据库被另一个标签页占用时，迟来的旧存档不会覆盖新增、修改和删除', async ({ page, context, browserName }, info) => {
  test.skip(browserName !== 'chromium', '使用 Chromium 中两个页面的并发 IndexedDB 事务')
  test.slow()
  // Save a real profile that differs from both the startup and the default
  // governor. The engine must get it even when this cursor takes > 1.8s.
  const g = await new Game(page, info).open()
  await g.tap('set')
  await g.tap('tier:1')
  const choice = async () => (await g.stats() as { choice?: number }).choice
  await expect.poll(choice).toBe(1)
  await expect.poll(() => page.evaluate(async () => {
    const app = (window as unknown as Live & { infinity: { game: { hide(): void } } }).infinity
    app.game.hide()
    return await app.store.settled() && !!app.store.get('profile')
  })).toBe(true)
  // Finish the old page's pagehide checkpoint before locking the DB.
  await page.goto('about:blank')
  const hold = await context.newPage()
  try {
    await lockDatabase(hold)
    await page.goto('./?gpu=webgl')
    await expect(page.getByRole('button', { name: '临时游玩' })).toBeVisible()
    const early = await page.evaluate(() => {
      const s = (window as unknown as { infinityLoading: Live['infinity']['store'] }).infinityLoading
      s.set('edit', Uint8Array.of(4))
      s.set('forget')
      s.set('new', Uint8Array.of(5))
      return s.get('keep')?.[0]
    })
    expect(early).toBeUndefined()
    expect(await page.evaluate(() => 'infinity' in window)).toBe(false)
    await release(hold)
    await g.ready()
    expect(await choice()).toBe(1)
    const read = () => page.evaluate(async () => {
      const s = (window as unknown as Live).infinity.store
      return [await s.settled(), ...['edit', 'forget', 'keep', 'new'].map((k) => s.get(k)?.[0] ?? null)]
    })
    await expect.poll(read).toEqual([true, 4, null, 3, 5])
    await g.open()
    expect(await read()).toEqual([true, 4, null, 3, 5])
    g.clean()
  } finally { await hold.close() }
})

test('临时游玩期间解锁数据库，原有进度仍在且临时改动没有落盘', async ({ page, context, browserName }, info) => {
  test.skip(browserName !== 'chromium', '使用 Chromium 中两个页面的并发 IndexedDB 事务')
  test.slow()
  const hold = await context.newPage()
  const g = new Game(page, info)
  const slots = () => page.evaluate(() => {
    const s = (window as unknown as Live).infinity.store
    return [s.get('keep')?.[0] ?? null, s.get('new')?.[0] ?? null]
  })
  try {
    await lockDatabase(hold)
    await page.goto('./?gpu=webgl&tier=0')
    await page.getByRole('button', { name: '临时游玩' }).tap()
    await g.ready()
    await g.tap('set')
    await g.reaches('settings')
    await page.evaluate(() => {
      const s = (window as unknown as Live).infinity.store
      s.set('keep', Uint8Array.of(22))
      s.set('new', Uint8Array.of(42))
    })
    await release(hold)
    await g.tap('back')
    await g.reaches('home')
    expect(await slots()).toEqual([22, 42])
    await g.open()
    expect(await slots()).toEqual([3, null])
    g.clean()
  } finally { await hold.close() }
})

test('文明计算中失去真实 Worker，主线程按相同输入完成原来的那一份历史', async ({ page, browserName }, info) => {
  test.skip(browserName !== 'chromium', '故障注入使用 Chromium 的 Worker 消息接口')
  test.slow()
  const g = await new Game(page, info).open()
  await g.spot('explore')
  await page.waitForFunction(() => (window as unknown as { infinity: { page: { ready: boolean } } }).infinity.page.ready)
  const globe = '4oieVwE4ZsYWiwEzAUFERFKEAQcAAAGAgAQBBOMBALMCAQEDAAGODQtZ2O6AP-Tc86egRK8_38hywm3w7z8ABgECHUAHCQAXAQnwP5gHrabG5FwIMQARIAAQEgA'
  await page.evaluate((address) => {
    const orig = Worker.prototype.postMessage
    Worker.prototype.postMessage = new Proxy(orig, {
      apply(target, worker: Worker, args) {
        const answer = Reflect.apply(target, worker, args)
        // Task::Folk. Stop the actual solver after dispatch but before delivery.
        if (args[0]?.task?.[0] === 8) {
          Worker.prototype.postMessage = orig
          worker.terminate()
          queueMicrotask(() => {
            document.body.dataset.interrupted = 'folk'
            worker.dispatchEvent(new MessageEvent('messageerror'))
          })
        }
        return answer
      },
    })
    location.hash = 'w=' + address
  }, globe)
  await g.reaches('explore')
  await expect(page.locator('body')).toHaveAttribute('data-interrupted', 'folk')
  const folk = async () => (await g.peek()).folk as unknown as { shown: boolean; people: number }
  await expect.poll(async () => (await folk())?.shown, { timeout: 120_000 }).toBe(true)
  expect((await folk()).people).toBeGreaterThan(0)
  await g.tap('annals-on')
  await g.spot('years')
  g.clean()
})
