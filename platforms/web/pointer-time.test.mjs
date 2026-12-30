import { pointerTime } from './src/pointer-time.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'

const origin = 1_781_000_000_000.5
test('a delayed edge preserves the original tap or hold', () => {
  for (const start of [35, 120_000, 86_400_000]) {
    for (const length of [95, 599, 600, 750, 64_000]) {
      for (const gap of [0, 4999, 5000, 5001, 480_000]) {
        const end = start + length
        assert.equal(pointerTime(end, end + gap, origin) - pointerTime(start, start + 13, origin), length)
        assert.equal(pointerTime(end, end + gap, origin) - pointerTime(start, end + gap, origin), length)
      }
    }
  }
})
test('epoch and monotonic timestamps use the same origin', () => {
  for (const ms of [0.25, 333, 64000.125, 666666.75]) {
    const t = ms + 6500
    assert.equal(pointerTime(origin + ms, t, origin), pointerTime(ms, t, origin))
    assert.equal(pointerTime(origin + ms, t, origin), ms)
  }
})
test('zero, invalid and future timestamps cannot start a negative age', () => {
  for (const t of [0, -1, Number.NaN, Infinity, -Infinity, 1001, origin - 7000, origin + 1100]) {
    assert.equal(pointerTime(t, 1000, origin), 1000)
  }
  assert.equal(pointerTime(origin + 88, 100, Number.NaN), 100)
  assert.equal(pointerTime(42, 100, Number.NaN), 42)
})
