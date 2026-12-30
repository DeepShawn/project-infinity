import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join } from 'node:path'
import { manifest } from '../offline-build'

const mime: Record<string,string> = {
  '.html':'text/html; charset=utf-8','.css':'text/css','.js':'text/javascript',
  '.wasm':'application/wasm','.otf':'font/otf','.png':'image/png','.webmanifest':'application/manifest+json',
}

/** Two snapshots at the same path. The first is the actual build artifact.
 * Only a build label and the worker manifest change in the second fixture.
 * Neither changes the Wasm or its storage adapters. */
export async function editions() {
  const dist = join(process.cwd(),'dist')
  const source = readFileSync(join(dist, 'sw.js'),'utf8')
  const files = JSON.parse(/const FILES = (\[.*\])/.exec(source)![1]) as string[]
  const build = JSON.parse(/const BUILD = (".*")/.exec(source)![1]) as string
  const next = build + '-B'
  const releases = [new Map<string,Buffer>(),new Map<string,Buffer>()]
  for(const file of files) {
    const original = readFileSync(join(dist,file))
    releases[0].set(file,original)
    releases[1].set(file,file.endsWith('.js') ? Buffer.from(original.toString().replaceAll(build,next)) : original)
  }
  const template = readFileSync('sw.js','utf8')
  if(manifest(template,releases[0],build)!==source) throw new Error('测试输入与正式包不同')
  releases[1].set('./sw.js',Buffer.from(manifest(template,releases[1],next)))
  releases[0].set('./sw.js',Buffer.from(source))
  let which = 0
  let corrupt = false
  let disconnected = false
  let brokenEngine = false
  let holdNext = false
  let holdWorker = false
  const paused: (() => void)[] = []
  let hangUp: undefined | (() => void)
  let finishTail: undefined | (() => void)
  let transfers = 0
  let policy: 'whole' | 'range' | 'wrong' | 'short' = 'whole'
  const ranges: { at: number; sent: number; total: number }[] = []
  const prefix = '/project-infinity/'
  const requests: string[] = []
  const server = createServer((q,r)=>{
    const path = new URL(q.url!, 'http://localhost').pathname
    const file = path.startsWith(prefix) ? './' + (path.slice(prefix.length) || 'index.html') : ''
    if (disconnected) { requests.push(path); q.socket.destroy(); return }
    if (file === './companion.html') {
      r.writeHead(200,{'content-type':'text/html'})
      r.end('<title>同一目录里的第二页</title>')
      return
    }
    const bytes = releases[which].get(file)
    if(!bytes){r.writeHead(404);r.end();return}
    if (holdWorker && file === './sw.js') {
      // Keep the actual worker request pending. Allow local cache reports,
      // repairs and all other network requests to proceed independently.
      paused.push(() => {
        r.writeHead(200,{'content-type':'text/javascript','cache-control':'no-store'})
        r.end(bytes)
      })
      return
    }
    if (holdNext && file.endsWith('.zst')) {
      holdNext = false
      transfers++
      r.writeHead(200,{'content-type':'application/octet-stream','content-length':bytes.length,'cache-control':'no-store'})
      // Hold a real response halfway through. The test releases the socket
      // only after that portion of the stream has reached the progress ring.
      hangUp = () => r.destroy()
      r.write(bytes.subarray(0, Math.floor(bytes.length / 2)))
      return
    }
    if (file.endsWith('.zst') && q.headers.range) {
      const at = Number(/^bytes=(\d+)-$/.exec(q.headers.range)?.[1])
      if (!(at > 0 && at < bytes.length)) {
        r.writeHead(416); r.end()
        return
      }
      const total = bytes.length
      const sent = policy === 'whole' ? total : total - at - (policy === 'short' ? 1 : 0)
      ranges.push({ at, sent, total })
      if (policy !== 'whole') {
        transfers++
        const begin = policy === 'wrong' ? at + 1 : at
        r.writeHead(206, {
          'content-type': 'application/octet-stream',
          'content-range': `bytes ${begin}-${total - 1}/${total}`,
          'cache-control': 'no-store',
        })
        if (policy === 'range') {
          // Let the UI paint its verified byte offset before fast localhost
          // delivery ends the loading screen.
          finishTail = () => r.end(bytes.subarray(at + 1, at + sent))
          r.write(bytes.subarray(at, at + 1))
        } else r.end(bytes.subarray(at, at + sent))
        return
      }
    }
    r.writeHead(200,{'content-type':mime[extname(file)]??'text/plain','cache-control':'no-store'})
    if (file.endsWith('.zst')) {
      transfers++
      if (brokenEngine) { r.end(bytes.subarray(0, bytes.length - 9)); return }
    }
    if(corrupt && file==='./OFL.txt') r.end('incomplete')
    else r.end(bytes)
  })
  await new Promise<void>((resolve,reject)=>{
    server.on('error',reject)
    server.listen(0,'localhost',resolve)
  })
  const at=server.address()
  if (!at || typeof at==='string') throw new Error('没有监听地址')
  return {
    home:'http://localhost:' + at.port + prefix, build, next, total:files.length,
    swap:()=>{which=1},
    holdUpdate:()=>{holdWorker=true},
    pending:()=>paused.length,
    releaseUpdate:()=>{
      if(!paused.length) throw new Error('没有等待中的更新')
      holdWorker=false
      for(const send of paused.splice(0))send()
    },
    corrupt:(on:boolean)=>{corrupt=on},
    cut:()=>{disconnected=true},
    damageEngine:(on:boolean)=>{brokenEngine=on},
    holdHalf:(mode: typeof policy = 'whole')=>{holdNext=true;policy=mode},
    ranges,
    disconnectEngine:()=>{
      if(!hangUp)throw new Error('没有等待中的引擎请求')
      hangUp()
      hangUp=undefined
    },
    continueEngine:()=>{
      if (!finishTail) throw new Error('没有等待中的分段')
      finishTail()
      finishTail = undefined
    },
    transfers:()=>transfers,
    requests,
    close:()=>{ server.close(); server.closeAllConnections() },
  }
}
