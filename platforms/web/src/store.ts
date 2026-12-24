/**
 * What the player leaves on this device. Everything is read once at the start, so the game can ask
 * for it without waiting, and written through to IndexedDB.
 */
const NAME = 'project-infinity'

export class Store {
  private map = new Map<string, Uint8Array>()
  private db: IDBDatabase | undefined

  static async open(): Promise<Store> {
    const s = new Store()
    // Some browsers never answer in private windows: then the game remembers only until it closes.
    const patience = new Promise<void>((r) => setTimeout(r, 1800))
    await Promise.race([s.read().catch((e: unknown) => console.warn('没有可用的存储', e)), patience])
    return s
  }
  /** One that forgets everything: the laboratory plays without touching the player's own game. */
  static blank(): Store { return new Store() }
  private read(): Promise<void> {
    return new Promise((done, fail) => {
      const r = indexedDB.open(NAME, 1)
      r.onupgradeneeded = () => { r.result.createObjectStore('kv') }
      r.onerror = () => fail(r.error)
      r.onsuccess = () => {
        this.db = r.result
        this.db.onversionchange = () => this.db?.close()
        const c = this.db.transaction('kv').objectStore('kv').openCursor()
        c.onerror = () => fail(c.error)
        c.onsuccess = () => {
          const x = c.result
          if (!x) return done()
          if (x.value instanceof Uint8Array && !this.map.has(String(x.key))) this.map.set(String(x.key), x.value)
          x.continue()
        }
      }
    })
  }
  get(key: string): Uint8Array | undefined { return this.map.get(key) }
  set(key: string, data?: Uint8Array): void {
    if (data) this.map.set(key, data)
    else this.map.delete(key)
    try {
      const s = this.db?.transaction('kv', 'readwrite', { durability: 'relaxed' }).objectStore('kv')
      if (data) s?.put(data, key)
      else s?.delete(key)
    } catch (e) { console.warn('无法保存', key, e) }
  }
}
