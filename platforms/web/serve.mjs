// Serves the build the way GitHub Pages does: static files in a folder, no special headers.
import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize } from 'node:path'

const [port = '4173', base = '/project-infinity/'] = process.argv.slice(2)
const root = join(import.meta.dirname, 'dist')
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png', '.webmanifest': 'application/manifest+json', '.otf': 'font/otf' }
createServer((q, r) => {
  const path = decodeURIComponent(new URL(q.url, 'http://x').pathname)
  let f = path.startsWith(base) ? normalize(join(root, path.slice(base.length))) : ''
  if (f.startsWith(root) && existsSync(f) && statSync(f).isDirectory()) f = join(f, 'index.html')
  if (!f.startsWith(root) || !existsSync(f)) { r.writeHead(404); r.end(); return }
  r.writeHead(200, { 'content-type': types[extname(f)] ?? 'application/octet-stream', 'cache-control': 'max-age=600' })
  createReadStream(f).pipe(r)
}).listen(Number(port), () => console.log(`http://localhost:${port}${base}`))
