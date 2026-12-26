// Serves the build the way GitHub Pages does: static files in a folder, no special headers.
import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize, sep } from 'node:path'

const [port = '4173', base = '/project-infinity/'] = process.argv.slice(2)
const root = join(import.meta.dirname, 'dist')
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png', '.webmanifest': 'application/manifest+json', '.otf': 'font/otf' }
createServer((q, r) => {
  let path
  try { path = decodeURIComponent(new URL(q.url, 'http://x').pathname) } catch { r.writeHead(400); r.end(); return }
  if (path.includes('\0')) { r.writeHead(400); r.end(); return }
  let f = path.startsWith(base) ? normalize(join(root, path.slice(base.length))) : ''
  if (f !== root && !f.startsWith(root + sep)) { r.writeHead(404); r.end(); return }
  if (existsSync(f) && statSync(f).isDirectory()) f = join(f, 'index.html')
  if (!existsSync(f) || !statSync(f).isFile()) { r.writeHead(404); r.end(); return }
  const cache = f.startsWith(join(root, 'assets') + sep) ? 'max-age=600' : 'no-cache'
  r.writeHead(200, { 'content-type': types[extname(f)] ?? 'application/octet-stream', 'cache-control': cache })
  if (q.method === 'HEAD') { r.end(); return }
  createReadStream(f).on('error', () => r.destroy()).pipe(r)
}).listen(Number(port), process.argv[4], () => console.log(`http://localhost:${port}${base}`))
