import { expect, test } from '@playwright/test'
import { onScreen } from '../src/motion'

test('手机怎样拿，东西都落向画面的下缘', ({}, info) => {
  test.skip(info.project.name !== 'phone-webgl', 'needs no browser, so once is enough')
  // What an upright telephone feels: down along its bottom, right side, top, and left side, as it
  // is turned to the left by a quarter each time.
  const felt: [number, number][] = [[0, -1], [-1, 0], [0, 1], [1, 0]]
  felt.forEach(([x, y], i) => expect(onScreen(x, y, 0.5, i * 90).map((v) => v + 0)).toEqual([0, -1, 0.5]))
})
