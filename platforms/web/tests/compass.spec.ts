import { type Page, test, expect } from '@playwright/test'
import { Game } from './game'

type Device = {
  asked: number
  active: number
  allow: boolean
  hold: boolean
  release?: (code: string) => void
  send: (x: number, y: number, z: number) => void
  stream: number
}
type Rig = Window & { deviceTest: Device }

// Browser API inputs only. The game and permissions path are unmodified.
// Use the same page as a real user with an API that needs a gesture.
async function device(page: Page) {
  await page.addInitScript(() => {
    const apple = /iP(hone|ad|od)/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)
    const d: Device = {
      asked: 0, active: 0, allow: false, hold: false, stream: 0,
      send(x, y, z) {
        const k = (apple ? 1 : -1) * 9.81
        const e = new Event('devicemotion')
        Object.defineProperties(e, {
          accelerationIncludingGravity: { value: { x: k*x, y: k*y, z: k*z } },
          rotationRate: { value: { alpha: 13, beta: 19, gamma: 6 } },
        })
        dispatchEvent(e)
      }
    }
    const api = {
      requestPermission() {
        d.asked++
        if (d.hold) return new Promise(resolve => { d.release = resolve })
        return Promise.resolve(d.allow ? 'granted' : 'denied')
      }
    }
    Object.defineProperty(window, 'DeviceMotionEvent', { configurable: true, value: api })
    const live = new Set<EventListenerOrEventListenerObject>()
    const add = EventTarget.prototype.addEventListener
    const remove = EventTarget.prototype.removeEventListener
    EventTarget.prototype.addEventListener = function(k, f, o) {
      if (this === window && k === 'devicemotion' && f) { live.add(f); d.active = live.size }
      add.call(this,k,f,o)
    }
    EventTarget.prototype.removeEventListener = function(k,f,o) {
      if (this === window && k === 'devicemotion' && f) { live.delete(f); d.active = live.size }
      remove.call(this,k,f,o)
    }
    ;(window as unknown as Rig).deviceTest = d
  })
}

async function values(page: Page) {
  return page.evaluate(() => {
    const { asked, active } = (window as unknown as Rig).deviceTest
    return { asked, active }
  })
}
async function run(page: Page) {
  await page.evaluate(() => {
    const d = (window as unknown as Rig).deviceTest
    d.allow = true
    // Aim at the right edge of the *screen*. Portrait-sized WebKit can
    // still report a 90° display rotation relative to the device axes.
    d.stream = window.setInterval(() => {
      const a = screen.orientation?.angle ?? (window as { orientation?: number }).orientation ?? 0
      const angle = ((a % 360) + 360) % 360
      if (angle === 90) d.send(0,-1,0)
      else if (angle === 180) d.send(-1,0,0)
      else if (angle === 270) d.send(0,1,0)
      else d.send(1,0,0)
    }, 32)
  })
}
async function halt(page: Page) {
  await page.evaluate(() => window.clearInterval((window as unknown as Rig).deviceTest.stream))
}

test('手机环视 · 未授权、重试、停发、离开后的迟到授权', async ({ page }, info) => {
  test.slow()
  await device(page)
  const g = await new Game(page,info).open()
  await g.tap('set')
  await g.reaches('settings')
  expect(await values(page)).toEqual({ asked: 0, active: 0 })
  await g.tap('gyr')
  await expect.poll(() => g.peek()).toMatchObject({ motion: 'denied' })
  expect(await values(page)).toEqual({ asked: 1, active: 0 })
  await g.capture('declined')
  await page.evaluate(() => { (window as unknown as Rig).deviceTest.hold = true })
  await g.tap('gyr')
  await expect.poll(() => g.peek()).toMatchObject({ motion: 'asking' })
  await g.tap('back')
  await g.reaches('home')
  await page.evaluate(() => {
    const d = (window as unknown as Rig).deviceTest
    d.hold = false
    d.release!('granted')
  })
  await g.settle()
  expect(await values(page)).toEqual({ asked: 2, active: 0 })
  await run(page)
  await g.tap('set')
  await g.reaches('settings')
  await g.tap('gyr')
  await expect.poll(() => g.peek()).toMatchObject({ motion: 'live' })
  expect(await values(page)).toEqual({ asked: 3, active: 1 })
  await g.capture('listening')
  await halt(page)
  await expect.poll(() => g.peek()).toMatchObject({ motion: 'silent' })
  expect(await values(page)).toEqual({ asked: 3, active: 0 })
  await g.capture('quiet')
  g.clean()
})

test('重力罗盘 · 手指和设备驱动同一项引力，隐藏和手动接管时解除监听 @gpu', async ({ page },info) => {
  test.slow()
  await device(page)
  const g = await new Game(page,info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:2')
  await expect.poll(() => g.peek()).toMatchObject({ scene: 'eight' })
  await g.tap('menu')
  await g.tap('tab:1')
  await g.tap('lean')
  await expect.poll(() => g.peek()).toMatchObject({ compass: true, signal: 'denied', pull: 0 })
  await g.fits(['gravity','compass-input','menu','lever','back'])
  await g.capture('manual')
  const r = await g.spot('gravity')
  await page.touchscreen.tap(r.x+r.w-1, r.y+r.h/2)
  await expect.poll(async () => Number((await g.peek()).pull)).toBeGreaterThan(0)
  const touch = await g.peek()
  expect(touch.pad).toEqual([1,0])
  await g.tap('gravity')
  await expect.poll(() => g.peek()).toMatchObject({ pull: 0, pad: [0,0] })
  await run(page)
  await g.tap('compass-input')
  await expect.poll(() => g.peek()).toMatchObject({ signal: 'live', pad: [1,0], pull: touch.pull })
  expect(await values(page)).toEqual({ asked: 2, active: 1 })
  await g.capture('gravity')
  await page.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await expect.poll(() => values(page)).toEqual({ asked: 2, active: 0 })
  await page.evaluate(() => window.dispatchEvent(new Event('pageshow')))
  await expect.poll(() => g.peek()).toMatchObject({ signal: 'live', pad: [1,0], pull: touch.pull })
  await expect.poll(() => values(page)).toEqual({ asked: 2, active: 1 })
  await g.tap('gravity')
  await expect.poll(() => g.peek()).toMatchObject({ signal: 'off', pull: 0 })
  await expect.poll(() => values(page)).toEqual({ asked: 2, active: 0 })
  await halt(page)
  g.clean()
})
