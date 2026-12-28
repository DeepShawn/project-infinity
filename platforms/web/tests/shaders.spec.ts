import { expect, test } from '@playwright/test'
import { readdirSync, readFileSync } from 'node:fs'

/**
 * The compiler inside a browser is stricter than the one the engine carries: it knows where
 * derivatives may be taken, and which operators may stand side by side. So every shader goes
 * through the real one here, whether or not a picture would ever have shown the difference.
 */
test('每一段着色器都通过浏览器自己的 WebGPU 编译器 @gpu', async ({ page }, info) => {
  test.skip(info.project.name !== 'phone-webgpu', '只有这一组有 WebGPU')
  const root = new URL('../../../', import.meta.url).pathname
  const read = (name: string) => readFileSync(`${root}shaders/${name}.wgsl`, 'utf8')
  // The list lives in one place: the engine's own shader test.
  const list = [...readFileSync(`${root}engine/renderer/tests/shaders.rs`, 'utf8').matchAll(/^ {4}\("(\w+)", &\[(.*)\]\),$/gm)]
  const covered = new Set<string>()
  const load = (name: string) => { covered.add(name); return read(name) }
  const modules = list.map(([, name, parts]) => ({ name: name!, src: load('common') + [...parts!.matchAll(/AIR|GROUND|shaders\/(\w+)\.wgsl/g)].map((m) => load(m[1] ?? m[0].toLowerCase())).join('') }))
  // The WebGPU compute pass has a separate layout and no common graphics bindings.
  modules.push({name:'spectrum', src:load('spectrum')})
  expect(readdirSync(`${root}shaders`).filter((f) => f.endsWith('.wgsl')).map((f) => f.slice(0, -5)).filter((f) => !covered.has(f))).toEqual([])
  // A secure localhost document without the laboratory's independent GPU
  // probe, worker pool and scene renderer. No WebGPU API is substituted.
  await page.route('**/compiler.html', route => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>WGSL</title>' }))
  await page.goto('compiler.html')
  const bad = await page.evaluate(async (modules) => {
    type Info = { messages: { type: string; lineNum: number; linePos: number; message: string }[] }
    type Device = { createShaderModule(d: { code: string }): { getCompilationInfo(): Promise<Info> }; destroy(): void }
    const gpu = (navigator as unknown as { gpu?: { requestAdapter(options?: {forceFallbackAdapter?:boolean}): Promise<{ requestDevice(): Promise<Device> } | null> } }).gpu
    const adapter = await gpu?.requestAdapter() ?? await gpu?.requestAdapter({forceFallbackAdapter:true})
    if (!adapter) return ['没有 WebGPU']
    const device = await adapter.requestDevice()
    const out: string[] = []
    try {
      for (const m of modules) {
        const info = await device.createShaderModule({ code: m.src }).getCompilationInfo()
        const lines = m.src.split('\n')
        for (const e of info.messages) if (e.type === 'error') out.push(`${m.name}:${e.lineNum}:${e.linePos} ${e.message} | ${lines[e.lineNum - 1]?.trim()}`)
      }
    } finally { device.destroy() }
    return out
  }, modules)
  expect(modules.length).toBeGreaterThan(7)
  expect(bad).toEqual([])
})
