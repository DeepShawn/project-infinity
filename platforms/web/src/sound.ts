/**
 * Hands the game's musical commands to the synthesiser, which runs in an AudioWorklet and is the
 * same Rust code as on every other platform. Browsers allow sound only after a touch.
 */
export class Sound {
  private ctx: AudioContext | undefined
  private port: { postMessage(m: Uint8Array): void } | undefined
  /** Lasting commands given before there was any sound. */
  private early: Uint8Array[] = []
  private readonly file = fetch('./wasm/audio.wasm').then((r) => r.arrayBuffer())

  constructor() { this.file.catch(() => undefined) }
  get running(): boolean { return this.ctx?.state === 'running' && !!this.port }

  /** Must be called while handling a touch or a key. */
  wake(): void {
    if (this.ctx) { if (this.ctx.state !== 'running') void this.ctx.resume().catch(() => undefined); return }
    // Lets the sound through although an iPhone's ringer is off, like other games do.
    const session = (navigator as { audioSession?: { type: string } }).audioSession
    if (session) try { session.type = 'playback' } catch { /* only a preference */ }
    try { this.ctx = new AudioContext({ latencyHint: 'interactive' }) } catch (e) { console.warn('没有声音设备', e); return }
    void this.ctx.resume().catch(() => undefined)
    void this.start(this.ctx).catch((e: unknown) => console.warn('声音无法启动', e))
  }
  private async start(ctx: AudioContext): Promise<void> {
    const bytes = await this.file
    if (ctx.audioWorklet) {
      await ctx.audioWorklet.addModule('./audio-worklet.js')
      const n = new AudioWorkletNode(ctx, 'infinity', { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { bytes } })
      n.connect(ctx.destination)
      this.port = n.port
    } else {
      // Older browsers: the same synthesiser on the main thread.
      const { instance } = await WebAssembly.instantiate(bytes)
      const x = instance.exports as unknown as Synth
      x.start(ctx.sampleRate)
      const n = ctx.createScriptProcessor(1024, 0, 2)
      n.onaudioprocess = (e) => {
        const b = new Float32Array(x.memory.buffer, x.render(1024), 2048)
        const l = e.outputBuffer.getChannelData(0), r = e.outputBuffer.getChannelData(1)
        for (let i = 0; i < 1024; i++) { l[i] = b[2 * i]!; r[i] = b[2 * i + 1]! }
      }
      n.connect(ctx.destination)
      this.port = { postMessage(m) { new Uint8Array(x.memory.buffer, x.inbox(m.length), m.length).set(m); x.deliver() } }
    }
    for (const m of this.early) this.port.postMessage(m)
    this.early = []
  }
  send(m: Uint8Array, lasting: boolean): void {
    if (this.port) this.port.postMessage(m)
    else if (lasting) { this.early.push(m); if (this.early.length > 200) this.early.shift() }
  }
  rest(): void { void this.ctx?.suspend().catch(() => undefined) }
  /** For tests. */
  get state(): string { return this.ctx ? `${this.ctx.state}/${this.port ? 'ready' : 'loading'}` : 'silent' }
}
interface Synth { memory: WebAssembly.Memory; start(rate: number): void; inbox(n: number): number; deliver(): void; render(n: number): number }
