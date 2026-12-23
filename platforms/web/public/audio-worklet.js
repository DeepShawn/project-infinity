// The synthesiser's place on the audio thread. No memory is allocated while it plays.
class Infinite extends AudioWorkletProcessor {
  constructor(o) {
    super()
    this.x = new WebAssembly.Instance(new WebAssembly.Module(o.processorOptions.bytes)).exports
    this.x.start(sampleRate)
    this.port.onmessage = ({ data }) => {
      new Uint8Array(this.x.memory.buffer, this.x.inbox(data.length), data.length).set(data)
      this.x.deliver()
    }
  }
  process(_, [[l, r]]) {
    const n = l.length
    const at = this.x.render(n) >> 2
    if (this.f?.buffer !== this.x.memory.buffer) this.f = new Float32Array(this.x.memory.buffer)
    for (let i = 0; i < n; i++) { l[i] = this.f[at + 2 * i]; if (r) r[i] = this.f[at + 2 * i + 1] }
    return true
  }
}
registerProcessor('infinity', Infinite)
