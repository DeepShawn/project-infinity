#!/usr/bin/env node
// Compare the actual static site, including the canonical game URL, to the
// artifact produced by the tested build. No special headers or credentials.
import { appendFileSync, readFileSync, readdirSync } from 'node:fs'
import { join, relative } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'

const [folder, site] = process.argv.slice(2)
if (!folder || !site) throw new Error('node tools/verify-pages.mjs <dist> <site-url>')
const url = new URL(site)
if (!url.pathname.endsWith('/')) url.pathname += '/'
if (!['https:', 'http:'].includes(url.protocol) || url.username || url.password) throw new Error('需要普通站点地址')
const files = readdirSync(folder, { recursive: true, withFileTypes: true })
  .filter((f) => f.isFile())
  .map((f) => relative(folder, join(f.parentPath, f.name)).replaceAll('\\', '/'))
  .sort()
for (const item of ['index.html', 'lab.html', 'wiki.html', 'sw.js', 'manifest.webmanifest', 'wasm/audio.wasm']) {
  if (!files.includes(item)) throw new Error('缺少 ' + item)
}
const packed = files.filter(f => f.endsWith('.zst'))
if (packed.length !== 1 || !/^assets\/infinity_bg-[\w-]+\.zst$/.test(packed[0])) throw new Error('缺少唯一的分段 Wasm 引擎')
async function compare(item) {
  const file = item || 'index.html'
  const expected = readFileSync(join(folder, file))
  const target = new URL(item, url)
  const r = await fetch(target, { signal: AbortSignal.timeout(30000), cache: 'no-cache' })
  if (!r.ok) throw new Error(target.href + ' HTTP ' + r.status)
  if (file.endsWith('.wasm') && !/^application\/wasm\b/i.test(r.headers.get('content-type') || '')) throw new Error(file + ' 的 Wasm 类型不正确')
  if (!expected.equals(Buffer.from(await r.arrayBuffer()))) throw new Error(target.href + ' 与构建文件不一致')
}
// Wait for CDN propagation. Only retry resources that have not matched yet.
let pending = ['', ...files]
const attempts = process.env.GITHUB_ACTIONS === 'true' ? 6 : 1
for (let attempt = 1; attempt <= attempts && pending.length; attempt++) {
  const failures = []
  const work = pending.slice()
  await Promise.all(Array.from({ length: 4 }, async () => {
    while (work.length) {
      const item = work.shift()
      try { await compare(item) } catch (e) {
        failures.push(item)
        console.error(e.message)
      }
    }
  }))
  pending = failures
  if (pending.length && attempt < attempts) await delay(attempt * 5000)
}
if (pending.length) throw new Error(pending.length + ' 个地址尚未通过核对')
const line = '已核对 ' + url.href + ' 及 ' + files.length + ' 个静态文件。'
console.log(line)
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, line + '\n')
