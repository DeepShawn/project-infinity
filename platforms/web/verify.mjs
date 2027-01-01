// Checks that a build is complete, stays within its budget and works under any path.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { gzipSync, zstdDecompressSync } from 'node:zlib'
import { join } from 'node:path'
import { moduleBytes } from './stow.ts'

const out = join(import.meta.dirname, 'dist')
const walk = (d) => readdirSync(d).flatMap((f) => { const p = join(d, f); return statSync(p).isDirectory() ? walk(p) : [p] })
const files = walk(out)
const fail = []
const need = ['OFL.txt', 'fzstd-LICENSE.txt', 'index.html', 'lab.html', 'wiki.html', 'sw.js', 'manifest.webmanifest', 'audio-worklet.js', 'wasm/audio.wasm', 'icons/icon-192.png', 'icons/icon-512.png', 'icons/icon-maskable.png', 'icons/icon-180.png']
for (const f of need) if (!existsSync(join(out, f))) fail.push(`缺少 ${f}`)
if (files.some((f) => f.endsWith('.map'))) fail.push('含有源映射')
// Nothing may be asked of the root of the server: the game lives in a folder on GitHub Pages.
for (const f of files.filter((f) => /\.(html|css|webmanifest)$/.test(f))) for (const m of readFileSync(f, 'utf8').matchAll(/(?:src|href)="(\/[^"]*)"|url\((\/[^)]*)\)/g)) fail.push(`${f} 使用绝对路径 ${m[1] ?? m[2]}`)
for (const m of readFileSync(join(out, 'index.html'), 'utf8').matchAll(/(?:src|href)="\.\/([^"]*)"/g)) if (!existsSync(join(out, m[1]))) fail.push(`index.html 指向不存在的 ${m[1]}`)
const sw = readFileSync(join(out, 'sw.js'), 'utf8')
const listed = JSON.parse(/const FILES = (\[.*\])/.exec(sw)[1]).map((f) => f.slice(2)).sort()
const there = files.map((f) => f.slice(out.length + 1).replaceAll('\\', '/')).filter((f) => f !== 'sw.js').sort()
if (JSON.stringify(listed) !== JSON.stringify(there)) fail.push('离线清单与文件不符')
const checks = JSON.parse(/const CHECKS = (\[.*\])/.exec(sw)[1])
const entries = JSON.parse(/const FILES = (\[.*\])/.exec(sw)[1])
if (checks.length !== entries.length || entries.some((f,i) =>
  checks[i] !== 'sha256-'+createHash('sha256').update(readFileSync(join(out, f))).digest('base64'))) fail.push('离线完整性记录与文件不符')
const packed = files.filter(f => f.endsWith('.zst'))
if (packed.length !== 1 || !/^assets\/infinity_bg-[\w-]+\.zst$/.test(packed[0].slice(out.length + 1).replaceAll('\\', '/'))) fail.push('只应包含一份分段压缩的引擎')
else {
  const raw = readFileSync(join(import.meta.dirname, 'src/wasm/infinity_bg.wasm'))
  const restored = moduleBytes(zstdDecompressSync(readFileSync(packed[0]), { maxOutputLength: raw.byteLength }))
  if (!restored.equals(raw) || !WebAssembly.validate(restored)) fail.push('解包后的 Wasm 引擎与原件不符')
  console.log('Wasm bytes', { gzip: gzipSync(raw).length, packed: statSync(packed[0]).size, raw: raw.byteLength })
}
const wasm = files.filter((f) => f.endsWith('.wasm'))
if (wasm.length !== 1) fail.push('只有音频工作线程应使用独立的 .wasm')
for (const f of wasm) if (!WebAssembly.validate(readFileSync(f))) fail.push(`${f} 不是有效的 WebAssembly`)
// Charge every file to the offline copy. The launch budget additionally
// excludes icons, lab-only code and the optional post-frame CJK face. Only
// exact file patterns qualify. A random hash containing "lab" does not.
const sizes = files.map(f => [f.slice(out.length + 1).replaceAll('\\', '/'), gzipSync(readFileSync(f)).length])
const deferred = /^assets\/letters-[\w-]+\.otf$/
const ancillary = /^(?:icons\/|lab\.html$|sw\.js$|assets\/lab(?:work)?-[\w-]+\.(?:js|css)$)/
const fonts = sizes.filter(([path]) => deferred.test(path))
const opening = sizes.filter(([path]) => /^assets\/opening-[\w-]+\.otf$/.test(path))
if (fonts.length !== 1 || opening.length !== 1) fail.push('应有一份首屏字库和一份后补字库')
const sum = entries => entries.reduce((n, [,bytes]) => n + bytes, 0)
const first = sum(sizes.filter(([path]) => !ancillary.test(path) && !deferred.test(path)))
const offline = sum(sizes)
console.log('gzip bytes', {opening: sum(opening), letters: sum(fonts), launch: first, offline})
if (offline > 3.3e6) fail.push('离线副本超过 3300000 字节')
const BUDGET = Number(process.env.BUDGET ?? 2.6e6)
if (first > BUDGET) fail.push(`首屏 ${first} 字节，超出 ${BUDGET}`)
console.log(`${there.length + 1} 个文件；首屏压缩后 ${(first / 1024).toFixed(0)} KB`)
if (fail.length) { console.error(fail.join('\n')); process.exit(1) }
