// Reproducible measurements of the real game in Chromium. The draw tracer
// is optional and confined to this Playwright context. Never log saves.
import { chromium } from '@playwright/test'
import { writeFile, mkdir } from 'node:fs/promises'
import { join } from 'node:path'
import assert from 'node:assert/strict'

const [base, out, list='3,4', cycles='24', tierArg='0', mode='timing', warmArg='64'] = process.argv.slice(2)
if(!base||!out)throw Error('node frame-cost.mjs <local-url> <out> [views] [frames] [tier] [timing|trace] [warmup-frames]')
const url = new URL(base)
assert.ok(['localhost','127.0.0.1'].includes(url.hostname) && url.pathname.endsWith('/'))
const count=Number(cycles), tier=Number(tierArg), warmup=Number(warmArg)
assert.ok(Number.isInteger(warmup) && warmup>=1 && warmup<=300)
assert.ok(Number.isInteger(tier) && tier>=0 && tier<=3)
assert.ok(Number.isInteger(count) && count>=5 && count<=300)
assert.ok(mode==='timing'||mode==='trace')
await mkdir(out,{recursive:true})
const browser=await chromium.launch({channel:'chromium',args:['--headless=new','--use-angle=swiftshader','--enable-unsafe-swiftshader']})
const settings={viewport:{width:360,height:720}, deviceScaleFactor:1, hasTouch:true, isMobile:true}
try {
  // Read the existing laboratory's list; do not synthesise test worlds.
  const lab=await browser.newPage(settings)
  lab.on('pageerror',error=>console.error('lab',error.message))
  lab.on('console',entry=>{ if(['error','warning'].includes(entry.type())) console.warn('lab',entry.text().slice(0,220)) })
  lab.on('requestfailed',request=>console.warn('request failed',request.url(),request.failure()?.errorText))
  lab.on('response',r=>{if(!r.ok())console.warn(r.status(),r.url())})
  await lab.addInitScript(()=>{
    const WorkerClass=window.Worker
    window.Worker=class extends WorkerClass {
      constructor(u,options) {
        super(u,options)
        if(options?.name==='lab')this.addEventListener('message',e=>{
          if(e.data?.id===0 && typeof e.data.out==='string')window.presets=JSON.parse(e.data.out).views
        })
      }
    }
  })
  await lab.goto(new URL('lab.html?gpu=webgl',url).href)
  await lab.waitForFunction(()=>window.presets?.length>0,null,{timeout:90000})
  const views=await lab.evaluate(()=>window.presets)
  console.log(views.length,'views ready')
  await lab.close()
  const entries=[]
  for(const id of list.split(',').map(Number)){
    const view=views[id]
    assert.ok(view)
    const page=await browser.newPage(settings)
    const errors=[]
    page.on('pageerror',e=>{errors.push(e.message);console.error(view.name,e.message)})
    page.on('console',m=>{if(m.type()==='error')console.error(view.name,m.text().slice(0,140))})
    if(mode==='trace')await page.addInitScript(()=>{
      const proto=WebGL2RenderingContext.prototype
      const ids=new WeakMap()
      let program=0, next=1, viewport='?', totals={}, patches=0
      const wrap=(name,observe)=>{
        const invoke=proto[name]
        proto[name]=function(...a){observe(...a);return invoke.apply(this,a)}
      }
      wrap('useProgram',p=>{
        if(p && !ids.has(p))ids.set(p,next++)
        program=p?ids.get(p):0
      })
      wrap('viewport',(_x,_y,w,h)=>{viewport=w+'x'+h})
      const add=(mode,n,m,indexed=false)=>{
        // 32² quads and four skirts, six indices each. Verify the total
        // against the independent renderer counter when it is available.
        if(indexed && mode===4 && n===(32*32+4*32)*6 && m===1)patches++
        const key=viewport+' / '+program+' / '+mode
        const t=totals[key]??={calls:0,instances:0,vertices:0}
        t.calls++
        t.instances+=m
        t.vertices+=n*m
      }
      wrap('drawElements',(mode,n)=>add(mode,n,1,true))
      wrap('drawArrays',(mode,_,n)=>add(mode,n,1))
      wrap('drawElementsInstanced',(mode,n,_t,_offset,m)=>add(mode,n,m,true))
      wrap('drawArraysInstanced',(mode,_first,n,m)=>add(mode,n,m))
      window.traceGL=()=>{const result={draw:totals,patches};totals={};patches=0;return result}
    })
    const address=new URL('?lab=1&tier='+tier+'&gpu=webgl',url)
    if(view.code)address.hash='w='+view.code
    await page.goto(address.href,{timeout:90000})
    await page.waitForFunction(v=>{
      const app=window.infinity
      return app && app.frames>3 && app.game.screen()===v.screen &&
        (!v.ready || (app.game.spot(v.ready) && JSON.parse(app.game.peek()).solid))
    },{screen:view.screen,ready:view.ready},{timeout:180000})
    const result=await page.evaluate(async({n,skip})=>{
      const app=window.infinity, game=app.game
      const stats=()=>JSON.parse(game.stats())
      const frame=game.frame
      let cpu=0,k=0
      const samples=[]
      const from=performance.now()
      let last=from
      const warm=await new Promise((resolve,reject)=>{
        const bail=setTimeout(()=>reject(Error('too few submitted frames')),360000)
        document.addEventListener('visibilitychange',()=>{if(document.hidden)reject(Error('background sample'))})
        game.frame=function(...args){
          const t=performance.now()
          try {return frame.apply(this,args)} finally {cpu+=performance.now()-t}
        }
        let began
        app.onPicture=()=>{
          const now=performance.now()
          if(window.infinity!==app)reject(Error('engine restarted'))
          const draw=window.traceGL?.()
          if(k===skip-1)began=now
          if(k>=skip)samples.push({dt:now-last,frameMs:cpu,stats:stats(),...draw})
          cpu=0
          last=now
          k++
          if(samples.length===n){
            clearTimeout(bail)
            delete app.onPicture
            delete game.frame
            resolve(began-from)
          }
        }
      })
      return {build:app.build,warm,samples}
    },{n:count,skip:warmup})
    await page.screenshot({path:join(out,id+'.png')})
    assert.deepEqual(errors,[])
    await page.close()
    const rows=result.samples
    assert.equal(rows.length,count)
    for(const [i,r] of rows.entries()){
      assert.equal(r.stats.backend,'Gl')
      assert.equal(r.stats.submitted,rows[0].stats.submitted+i)
      assert.ok(r.dt>0 && r.frameMs>=0)
      if(mode==='trace'){
        assert.ok(Object.keys(r.draw).length)
        if(r.stats.terrainDrawn!==undefined && (id===3||id===4))assert.equal(r.patches,r.stats.terrainDrawn)
      }
    }
    const totals=rows.map(t=>Object.values(t.draw||{}).reduce((v,w)=>v+w.vertices,0))
    const median=a=>[...a].sort((a,b)=>a-b)[Math.floor((a.length-1)/2)]
    const entry={id,name:view.name,backend:rows[0].stats.backend,mean:rows.reduce((a,x)=>a+x.dt,0)/count,
      median:median(rows.map(t=>t.dt)),frame:median(rows.map(t=>t.frameMs)),
      ...(mode==='trace'?{vertices:median(totals),patches:median(rows.map(r=>r.patches))}:{}),...result}
    entries.push(entry)
    console.log(id,entry.name,entry.build,'median ms',entry.median,'frame call',entry.frame,
      ...(mode==='trace'?['vertices',entry.vertices,'terrain',entry.patches]:[]))
    await writeFile(join(out,'profile.json'),JSON.stringify({browser:browser.version(),settings,count,warmup,tier,mode,entries},null,2)+'\n')
  }
}finally{await browser.close()}
