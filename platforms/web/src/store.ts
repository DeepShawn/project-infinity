/**
 * Synchronous view for the engine, one IndexedDB transaction per input turn. Writes that
 * arrive before a slow database opens must win over the cursor, including deletions.
 */
const NAME = 'project-infinity'
const patience = (ms: number) => new Promise<false>((resolve) => setTimeout(() => resolve(false), ms))

export class Store {
  private map = new Map<string, Uint8Array>()
  private pending = new Set<string>()
  private db?: IDBDatabase
  private opening?: Promise<void>
  private writing?: Promise<void>
  private failed = false

  static async open(): Promise<Store> {
    const s = new Store()
    s.opening = s.read().catch((e: unknown) => s.fail(e))
    await Promise.race([s.opening, patience(1800)])
    return s
  }
  /** The deadline for showing a choice is never a deadline for loading a
   * character. App::new reads the profile exactly once. */
  get waiting(): boolean { return !!this.opening && !this.db && !this.failed }
  get unavailable(): boolean { return this.failed }
  get temporary(): boolean { return !this.opening }
  async loaded(): Promise<void> { await this.opening }
  abandon(): void {
    // No write from a temporary visit may reach a delayed database.
    this.opening?.then(() => { this.db?.close(); this.db = undefined })
  }
  /** The laboratory uses an isolated, in-memory world. */
  static blank(): Store { return new Store() }

  private fail(e: unknown): void {
    this.failed = true
    console.warn('无法写入本机存档', e)
  }

  private read(): Promise<void> {
    return new Promise((done, fail) => {
      const r = indexedDB.open(NAME, 1)
      r.onupgradeneeded = () => { r.result.createObjectStore('kv') }
      r.onerror = () => fail(r.error)
      r.onsuccess = () => {
        const db = r.result
        db.onversionchange = () => { db.close(); this.db = undefined; this.fail('存储版本已更新') }
        let tx: IDBTransaction
        try { tx = db.transaction('kv') } catch (e) { db.close(); fail(e); return }
        tx.onabort = () => { db.close(); fail(tx.error) }
        tx.oncomplete = () => {
          this.db = db
          this.schedule()
          done()
        }
        const c = tx.objectStore('kv').openCursor()
        c.onsuccess = () => {
          const x = c.result
          if (!x) return
          const key = String(x.key)
          if (!this.pending.has(key) && x.value instanceof Uint8Array) this.map.set(key, x.value)
          x.continue()
        }
      }
    })
  }

  get(key: string): Uint8Array | undefined { return this.map.get(key) }
  set(key: string, data?: Uint8Array): void {
    if (data) this.map.set(key, data)
    else this.map.delete(key)
    if (this.opening) {
      this.pending.add(key)
      this.schedule()
    }
  }

  private schedule(): void {
    if (this.writing || !this.db || !this.pending.size) return
    this.writing = Promise.resolve().then(() => this.write()).finally(() => {
      this.writing = undefined
      if (!this.failed) this.schedule()
    })
  }

  private async write(): Promise<void> {
    const db = this.db
    if (!db) return
    const keys = this.pending
    this.pending = new Set()
    try {
      await new Promise<void>((done, fail) => {
        const tx = db.transaction('kv', 'readwrite')
        tx.oncomplete = () => done()
        tx.onabort = () => fail(tx.error)
        try {
          const s = tx.objectStore('kv')
          for (const key of keys) {
            const data = this.map.get(key)
            if (data) s.put(data, key)
            else s.delete(key)
          }
          tx.commit?.()
        } catch (e) {
          try { tx.abort() } catch { /* already ended */ }
          fail(e)
        }
      })
      this.failed = false
    } catch (e) {
      for (const key of keys) this.pending.add(key)
      this.fail(e)
    }
  }

  /** A renderer restart waits for its checkpoint, with an upper bound for private tabs. */
  async settled(): Promise<boolean> {
    const flush = async () => {
      await this.opening
      while (this.writing) await this.writing
      return !!this.db && !this.failed && !this.pending.size
    }
    return Promise.race([flush(), patience(3000)])
  }
}
