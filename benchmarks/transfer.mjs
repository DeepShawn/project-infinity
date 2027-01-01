// Compare two actual web builds with byte-identical decoded Rust modules.
// Only the engine response is paced. Everything else comes from localhost.
// node --experimental-strip-types benchmarks/transfer.mjs path/to/baseline/dist path/to/packed/dist [chromium|webkit] [pairs] [identity|gzip] [KiB/s]
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync, readdirSync } from 'node:fs'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { extname, join, resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { gzipSync, zstdDecompressSync } from 'node:zlib'
import { moduleBytes } from '../platforms/web/stow.ts'

const [baseline, packed, family='chromium', count='3', encoding='identity', rate='512'] = process.argv.slice(2)
assert(['gzip','identity'].includes(encoding))
assert(baseline && packed && ['chromium','webkit'].includes(family))
assert(Number.isSafeInteger(+count) && +count > 0 && +count <= 30)
const pw = createRequire(new URL('../platforms/web/package.json', import.meta.url))('@playwright/test')
const prefix='/project-infinity/'
assert(Number.isSafeInteger(+rate) && +rate>0 && +rate<=1024*64)
const speed=Number(rate)*1024  // compressed bytes per second
const mime={'.js':'text/javascript','.html':'text/html; charset=utf-8','.wasm':'application/wasm',
  '.css':'text/css','.otf':'font/otf','.png':'image/png','.webmanifest':'application/manifest+json'}
const hash=bytes=>createHash('sha256').update(bytes).digest('hex')

function edition(path, extension) {
  const dist=resolve(path)
  const files=new Map()
  for(const key of readdirSync(dist,{recursive:true,withFileTypes:true})) {
    if(!key.isFile()) continue
    const file=join(key.parentPath,key.name)
    const url=prefix+file.slice(dist.length+1).replaceAll('\\','/')
    const raw=readFileSync(file)
    const engine=/\/assets\/infinity_bg-[\w-]+\.(wasm|zst)$/.test(url)
    files.set(url,{url,engine,raw,wire:engine && encoding==='identity' ? raw : gzipSync(raw),type:mime[extname(url)]??'application/octet-stream'})
  }
  const engines=[...files.values()].filter(p=>p.engine)
  assert.equal(engines.length,1)
  const module=engines[0]
  if (extension) assert(module.url.endsWith(extension))
  return {files,module,extension:extname(module.url)}
}
const builds=[edition(baseline),edition(packed,'.zst')]
const original=builds[0].extension==='.zst'
  ? moduleBytes(zstdDecompressSync(builds[0].module.raw,{maxOutputLength:64*1024*1024}))
  : builds[0].module.raw
const unpacked=moduleBytes(zstdDecompressSync(builds[1].module.raw,{maxOutputLength:original.length}))
assert.equal(hash(original),hash(unpacked),'The two builds must use the same engine')
assert(WebAssembly.validate(original))

async function measure(build) {
  const served=[]
  const host=createServer(async (q,r)=>{
    const at=new URL(q.url,'http://localhost').pathname
    const item=build.files.get(at===prefix?prefix+'index.html':at)
    if(!item){r.writeHead(404);r.end();return}
    const {wire,type,engine}=item
    r.writeHead(200,{'content-type':type,...(engine && encoding==='identity'?{}:{'content-encoding':'gzip'}),'content-length':wire.length,'cache-control':'no-store'})
    if(!engine) {r.end(wire);return}
    const start=performance.now()
    const step=16*1024
    for(let i=0;i<wire.length;i+=step) {
      const next=Math.min(i+step,wire.length)
      await delay(Math.max(0,1000*next/speed-(performance.now()-start)))
      if(r.destroyed)return
      r.write(wire.subarray(i,next))
    }
    served.push(Math.round(performance.now()-start))
    r.end()
  })
  host.listen(0,'127.0.0.1')
  await once(host,'listening')
  const base='http://127.0.0.1:'+host.address().port+prefix
  let browser
  try {
    const chrome=family==='chromium'
    browser=await pw[family].launch(chrome?{channel:'chromium',args:['--headless=new','--use-angle=swiftshader','--enable-unsafe-swiftshader']}: {})
    const page=await browser.newPage({...pw.devices[chrome?'Pixel 7':'iPhone 14'],
      viewport:{width:360,height:740},deviceScaleFactor:1,serviceWorkers:'block'})
    await page.addInitScript(()=>{
      let first=0, last=0, frames=0, maxGap=0
      let transferGap=0, decodedMs=0, slowAt=0
      function tick(t) {
        if (last && first) {
          if (maxGap<t-last) { maxGap=t-last; slowAt=last }
          if (!decodedMs) transferGap=Math.max(transferGap,t-last)
        }
        last=t
        if (window.infinity?.frames) return
        requestAnimationFrame(tick)
      }
      requestAnimationFrame(tick)
      new MutationObserver(()=>{
        const lit=document.querySelectorAll('#ticks .lit').length
        if (lit>0 && !first) first=Math.round(performance.now())
        frames=Math.max(frames,lit)
        if (lit>0 && !decodedMs && document.querySelectorAll('#ticks path').length===lit)
          decodedMs=Math.round(performance.now())
      }).observe(document,{attributes:true,subtree:true,attributeFilter:['class']})
      window.transferProbe=()=>({firstMs:first,counts:frames,maxGap:Math.round(maxGap),slowAt:Math.round(slowAt),
        decodedMs,transferGap:Math.round(transferGap)})
    })
    const errors=[]
    page.on('pageerror',e=>errors.push(e.message))
    page.on('request',q=>{if(!q.url().startsWith(base)&&!q.url().startsWith('blob:')&&!q.url().startsWith('data:'))errors.push(q.url())})
    await page.goto(base+'?gpu=webgl&tier=0',{waitUntil:'domcontentloaded'})
    const result=await page.waitForFunction(()=>{
      const view=window.infinity
      if(!view || !view.frames || view.game.screen()!=='home' || !view.game.spot('letter'))return false
      return {readyMs:Math.round(performance.now()),backend:JSON.parse(view.game.stats()).backend,frames:view.frames}
    },undefined,{timeout:120000})
    const first=await result.jsonValue()
    const point=await page.evaluate(()=>{
      const [x,y,w,h]=window.infinity.game.spot('letter')
      return [x+w/2,y+h/2]
    })
    await page.touchscreen.tap(...point)
    await page.waitForFunction(()=>window.infinity.game.screen()==='letter')
    assert.equal(served.length,1)
    assert.deepEqual(errors,[])
    const readings=await page.evaluate(()=>window.transferProbe())
    return {variant:build===builds[0]?'baseline':'candidate',format:build.extension,
      version:browser.version(),engineMs:served[0],wire:build.module.wire.length,...first,...readings}
  } finally {
    if(browser)await browser.close()
    host.close()
    host.closeAllConnections()
  }
}

const samples=[]
for(let i=0;i<+count;i++) {
  // Reverse the order on alternating pairs, with a fresh browser each time.
  for(const b of i%2 ? [...builds].reverse() : builds) {
    const row=await measure(b)
    samples.push(row)
    console.error(family,row.variant,row.format,row.wire,row.engineMs,row.firstMs,row.readyMs)
  }
}
console.log(JSON.stringify({family,encoding,node:process.version,speed,raw:original.length,sha256:hash(original),samples},null,2))
