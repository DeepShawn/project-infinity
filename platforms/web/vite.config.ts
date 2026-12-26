import { createHash } from 'node:crypto'
import { copyFileSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { defineConfig, type Plugin } from 'vite'

const files = (dir: string): string[] => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? files(p) : [p] })

/** Writes a service worker that knows every file of this build, so the game also starts without a network. */
function offline(): Plugin {
  let out = 'dist'
  return {
    name: 'offline',
    apply: 'build',
    configResolved(c) { out = join(c.root, c.build.outDir) },
    closeBundle() {
      copyFileSync(join(import.meta.dirname, '../../assets/fonts/OFL.txt'), join(out, 'OFL.txt'))
      const list = files(out).filter((f) => !f.endsWith('sw.js') && !f.endsWith('.map')).sort()
      const hash = createHash('sha256')
      for (const f of list) hash.update(relative(out, f)).update(readFileSync(f))
      const names = list.map((f) => './' + relative(out, f).replaceAll('\\', '/'))
      const worker = readFileSync(join(import.meta.dirname, 'sw.js'), 'utf8')
      const version = hash.update(worker).digest('hex').slice(0, 12)
      const code = worker.replace('__VERSION__', version).replace('__FILES__', JSON.stringify(names))
      writeFileSync(join(out, 'sw.js'), code)
    },
  }
}
const size = (f: string) => { try { return statSync(join(import.meta.dirname, f)).size } catch { return 0 } }

export default defineConfig({
  // Works under any path, such as https://name.github.io/project-infinity/.
  base: './',
  define: { __WASM_SIZE__: size('src/wasm/infinity_bg.wasm'), __BUILD__: JSON.stringify([process.env.npm_package_version ?? JSON.parse(readFileSync(join(import.meta.dirname, 'package.json'), 'utf8')).version, process.env.GITHUB_SHA?.slice(0, 7) ?? 'local'].join(' · ')) },
  server: { fs: { allow: ['../..'] } },
  worker: { format: 'es' },
  build: {
    target: ['es2022', 'safari16'],
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 4000,
    modulePreload: { polyfill: false },
    rollupOptions: { input: { index: join(import.meta.dirname, 'index.html'), lab: join(import.meta.dirname, 'lab.html') } },
  },
  plugins: [offline()],
})
