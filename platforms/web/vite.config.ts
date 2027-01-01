import { packEngine } from './stow.ts'
import { manifest } from './offline-build.ts'
import { copyFileSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { defineConfig, type Plugin } from 'vite'

const files = (dir: string): string[] => readdirSync(dir).flatMap((f) => { const p = join(dir, f); return statSync(p).isDirectory() ? files(p) : [p] })

const build = [process.env.npm_package_version ?? JSON.parse(readFileSync(join(import.meta.dirname, 'package.json'), 'utf8')).version, process.env.GITHUB_SHA?.slice(0, 7) ?? 'local'].join(' · ')

/** Writes a service worker that knows every file of this build, so the game also starts without a network. */
function offline(): Plugin {
  let out = 'dist'
  return {
    name: 'offline',
    apply: 'build',
    configResolved(c) { out = join(c.root, c.build.outDir) },
    closeBundle() {
      copyFileSync(join(import.meta.dirname, '../../assets/fonts/OFL.txt'), join(out, 'OFL.txt'))
      copyFileSync(join(import.meta.dirname, 'node_modules/fzstd/LICENSE'), join(out, 'fzstd-LICENSE.txt'))
      const list = files(out).filter((f) => !f.endsWith('sw.js') && !f.endsWith('.map')).sort()
      const entries = new Map(list.map(f => ['./' + relative(out, f).replaceAll('\\', '/'), readFileSync(f)] as const))
      const code = manifest(readFileSync(join(import.meta.dirname, 'sw.js'), 'utf8'), entries, build)
      writeFileSync(join(out, 'sw.js'), code)
    },
  }
}
function parts() {
  const name = join(import.meta.dirname, 'src/wasm/infinity_bg')
  const {body, parts} = packEngine(readFileSync(name + '.wasm'))
  writeFileSync(name + '.zst', body)
  return parts
}

export default defineConfig({
  // Works under any path, such as https://name.github.io/project-infinity/.
  base: './',
  define: { __WASM_PARTS__: parts(), __BUILD__: JSON.stringify(build) },
  server: { fs: { allow: ['../..'] } },
  worker: { format: 'es' },
  build: {
    target: ['es2022', 'safari16'],
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 4000,
    modulePreload: { polyfill: false },
    rollupOptions: { input: { index: join(import.meta.dirname, 'index.html'), lab: join(import.meta.dirname, 'lab.html'), wiki: join(import.meta.dirname, 'wiki.html') } },
  },
  plugins: [offline()],
})
