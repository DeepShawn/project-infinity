/** One provider at a time. Each slice goes directly into the game's
 * final allocation. The provider may fail, resolve late or stop early. */
export const fileLimit = 64 << 20
export const fileBlock = 256 << 10

interface DocumentTarget {
  screen(): string
  begin_file(n: number): boolean
  file_part(block: Uint8Array): boolean
  end_file(name: string, ok: boolean): void
  discard_file(): void
}

export class Documents {
  private turn = 0
  private reading?: { game: DocumentTarget }

  /** May run inside the Rust frame which just closed the inbox. Invalidate
   * immediately but don't re-enter a mutably borrowed WebAssembly object.
   * A replacement can have allocated its own buffer before the microtask. */
  cancel(): void {
    ++this.turn
    const old = this.reading
    if (old) queueMicrotask(() => {
      if (this.reading === old) {
        this.reading = undefined
        old.game.discard_file()
      }
    })
  }

  /** Tie the chooser to the visit that opened it, even while the system
   * dialog has not returned a File yet. */
  picker(game: DocumentTarget): (f: File) => Promise<void> {
    this.cancel()
    const id = this.turn
    return async f => { if (id === this.turn) await this.open(game, f) }
  }

  async open(game: DocumentTarget, f: File): Promise<void> {
    const id = ++this.turn
    const here = game.screen()
    let ok = false
    try {
      const size = f.size
      if (!Number.isSafeInteger(size) || size <= 0 || size > fileLimit || !game.begin_file(size)) return
      this.reading = { game }
      for (let at = 0; at < size; at += fileBlock) {
        const end = Math.min(size, at + fileBlock)
        const bytes = new Uint8Array(await f.slice(at, end).arrayBuffer())
        if (id !== this.turn || game.screen() !== here) return
        if (bytes.byteLength !== end - at || !game.file_part(bytes)) return
      }
      ok = true
    } catch (e) {
      if (id === this.turn) console.warn('无法读取文件', e)
    } finally {
      if (id === this.turn) {
        this.reading = undefined
        if (game.screen() === here) game.end_file(f.name, ok)
        else game.discard_file()
      }
    }
  }
}
