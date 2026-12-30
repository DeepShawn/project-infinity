// The offline route runs in Node. Only the functions passed to Playwright
// run in the page. Keep this limited view out of the game's type scope.
interface Window {
  infinity: {
    build: string
    frames: number
    memory(): number
    game: Pick<import('../src/wasm/infinity.js').Game, 'screen' | 'stats' | 'peek' | 'spot' | 'picture'>
    page: { edition(): import('../src/install').Edition }
  }
  lab: {
    done: boolean
    outcomes: { id: string; ok: boolean; same: boolean | null; hash: string }[]
  }
}
