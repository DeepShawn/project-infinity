const MiB = 1024 * 1024

/** Linear memory is a high water mark. It includes free blocks in the Wasm
 * allocator and doesn't account for textures, JavaScript, or physical RAM.
 * Warn once after sustained growth, then require another substantial rise. */
export class ReserveWatch {
  private samples = 0
  private last = -Infinity
  private next: number
  private readonly step: number

  constructor(phone: boolean, gigabytes: number) {
    const known = Number.isFinite(gigabytes) && gigabytes > 0
    this.next = (phone ? (known ? Math.min(288, Math.max(96, gigabytes * 48)) : 160) : 512) * MiB
    this.step = (phone ? 32 : 96) * MiB
  }

  sample(now: number, bytes: number): boolean {
    if (!Number.isFinite(now) || !Number.isFinite(bytes) || now - this.last < 1000) return false
    this.last = now
    if (bytes < this.next) { this.samples = 0; return false }
    if (++this.samples < 3) return false
    this.samples = 0
    this.next = bytes + this.step
    return true
  }
}
