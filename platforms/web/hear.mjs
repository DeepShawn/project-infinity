// Exercise the listener with real browser input and record the exact
// transient packets sent to the AudioWorklet. Re-render each packet on
// its own in the shipped mixer. Never use the microphone or mute the game.
import {coastAudio} from './coast-audio.mjs'
import {chromium,devices} from '@playwright/test'
import {mkdir,readFile,writeFile} from 'node:fs/promises'
import {join} from 'node:path'
import {createHash} from 'node:crypto'
import assert from 'node:assert/strict'

const [address,out,revision]=process.argv.slice(2)
if(!address || !out || !/^(?:local|[a-f0-9]{7})$/.test(revision||'')) {
  throw new Error("用法：node hear.mjs 站点目录 输出目录 local或提交短号")
}
const {version}=JSON.parse(await readFile(new URL('./package.json',import.meta.url),'utf8'))
const url=new URL(address)
if(!url.pathname.endsWith('/'))url.pathname+='/'
assert(url.protocol==='https:' || (url.protocol==='http:' && url.hostname==='localhost'))
assert(!url.search && !url.hash && !url.username && !url.password)
if(url.hostname==='localhost')url.search='?sw=1&gpu=webgl&tier=0'
const result={address:url.href,build:'',events:[],errors:[],complete:false}
const digest=b=>createHash('sha256').update(b).digest('hex')
await mkdir(out,{recursive:true})
const browser=await chromium.launch({channel:'chromium',args:['--headless=new','--enable-unsafe-swiftshader','--use-angle=swiftshader']})
const ctx=await browser.newContext({...devices['Pixel 7'],viewport:{width:390,height:745},deviceScaleFactor:1})
const p=await ctx.newPage()
p.setDefaultTimeout(65000)
p.on('pageerror',e=>result.errors.push(e.message))
p.on('console',m=>{if(m.type()==='error')result.errors.push(m.text().slice(0,240))})
p.on('request',r=>{if(!r.url().startsWith(url.origin+url.pathname)&&!/^(data|blob):/.test(r.url()))result.errors.push('external '+r.url().slice(0,160))})
const peek=()=>p.evaluate(()=>JSON.parse(window.infinity.game.peek()))
const screen=name=>p.waitForFunction(n=>window.infinity?.frames>3&&window.infinity.game.screen()===n,name)
const press=async(key,x=.5,y=.5)=>{
 const point=await p.waitForFunction(k=>{
   const game=window.infinity.game
   const rect=game.spot(k)
   const memo=k+JSON.stringify(rect&&[...rect].map(Math.round))
   const time=JSON.parse(game.stats()).time
   if(rect&&window.here?.memo===memo&&time-window.here.time>.09)return [...rect]
   if(window.here?.memo!==memo)window.here={memo,time}
   return null
 },key)
 const [l,t,w,h]=await point.jsonValue()
 const [a,b]=[l+w*x,t+h*y]
 assert(a>=0&&b>=0&&a<p.viewportSize().width&&b<p.viewportSize().height)
 await p.touchscreen.tap(a,b)
}
const shot=async name=>{
 if(name!=='failure'){
  const start=await p.evaluate(()=>JSON.parse(window.infinity.game.stats()).time)
  await p.waitForFunction(t=>JSON.parse(window.infinity.game.stats()).time>=t+.6,start)
 }
 return p.screenshot({path:join(out,name+'.png')})
}
const load=async()=>{
 await screen('home')
 result.build=await p.evaluate(()=>window.infinity.build)
 assert.equal(result.build,version+' · '+revision)
}
const sampleRate=48000
const clips=new Map()
const render=(kernel,cmd,samples)=>{
 const out=new Float32Array(samples*2)
 kernel.start(sampleRate)
 const q=kernel.inbox(cmd.length)
 new Uint8Array(kernel.memory.buffer,q,cmd.length).set(cmd)
 kernel.deliver()
 const onset=[-1,-1], peak=[0,0]
 for(let begin=0;begin<samples; begin+=128){
  const n=Math.min(128,samples-begin)
  const block=kernel.render(n)
  out.set(new Float32Array(kernel.memory.buffer,block,2*n),2*begin)
 }
 for(let i=0;i<out.length;i++){
  const c=i%2
  assert(Number.isFinite(out[i]))
  if(out[i]!==0&&onset[c]===-1)onset[c]=Math.floor(i/2)
  peak[c]=Math.max(peak[c],Math.abs(out[i]))
 }
 assert(onset.every(x=>x!==-1)&&peak.every(x=>x>0))
 return {out,onset,peak,samples,float32:digest(Buffer.from(out.buffer))}
}
// One scaling per file preserves differences between its segments.
// Neither time nor the left/right balance is edited.
const bundle=async(file,names)=>{
 const lists=names.map(n=>clips.get(n))
 const samples=lists.reduce((s,a)=>s+a.out.length,0)
 const max=Math.max(...lists.flatMap(a=>a.peak))
 const adjust=.71/max
 const header=Buffer.alloc(44)
 header.write('RIFF')
 header.writeUInt32LE(36+samples*2,4)
 header.write('WAVEfmt ',8)
 header.writeUInt32LE(16,16)
 header.writeUInt16LE(1,20)
 header.writeUInt16LE(2,22)
 header.writeUInt32LE(sampleRate,24)
 header.writeUInt32LE(sampleRate*4,28)
 header.writeUInt16LE(4,32)
 header.writeUInt16LE(16,34)
 header.write('data',36)
 header.writeUInt32LE(samples*2,40)
 const pcm=Buffer.alloc(samples*2)
 let i=0
 for(const {out} of lists)for(const value of out){pcm.writeInt16LE(Math.round(32767*adjust*value),i);i+=2}
 assert.equal(i,pcm.length)
 const bytes=Buffer.concat([header,pcm])
 await writeFile(join(out,file),bytes)
 return {file,order:names,sampleRate,adjust,seconds:samples/(2*sampleRate),sha256:digest(bytes)}
}
try {
 result.browser=browser.version()
 const touch=await ctx.newCDPSession(p)
 await touch.send('Network.enable')
 const navigation=await p.goto(url.href)
 assert.equal(navigation.status(),200)
 await load()
 await p.waitForFunction(()=>navigator.serviceWorker.controller?.state==='activated' && window.infinity.page.edition()?.phase==='ready')
 await ctx.setOffline(true)
 await touch.send('Network.emulateNetworkConditions',{offline:true,latency:0,downloadThroughput:0,uploadThroughput:0})
 const reload=await p.reload()
 result.cached=reload.fromServiceWorker()
 assert(result.cached)
 await load()
 assert.equal(await p.evaluate(()=>navigator.onLine),false)
 const kernelWas=await p.evaluate(async()=>{
   const response=await fetch('./wasm/audio.wasm')
   if(!response.ok)throw new Error("音频模块未缓存")
   const bytes=await response.arrayBuffer()
   if(bytes.byteLength>1024*1024)throw new Error("音频模块超过预期")
   return Array.from(new Uint8Array(bytes))
 })
 const raw=Buffer.from(kernelWas)
 result.worklet=digest(raw)
 const wasm=(await WebAssembly.instantiate(raw)).instance.exports
 result.coast=await coastAudio({p,out,press,screen,peek,shot,clips,render,bundle,wasm,digest,sampleRate})
 await press('rooms')
 await screen('atlas')
 await press('room:17')
 await press('enter')
 await screen('chamber')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).tick>4)
 await press('ruler')
 await press('ruler-knock')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.mark===0 && window.infinity.voice.state.endsWith('ready'))
 const before=await peek()
 await p.evaluate(()=>{
   const v=window.infinity.voice
   const send=v.send.bind(v)
   window.observed=[]
   v.send=(a,lasting)=>{
     if(!lasting&&a[0]===2&&a[1]===10&&a[2]===9)window.observed.push(Array.from(a))
     send(a,lasting)
   }
 })
 const take=async(name,delay,seconds=2.5)=>{
   const k=result.events.length
   await p.waitForFunction(i=>window.observed.length>i,k)
   const bytes=Buffer.from(await p.evaluate(i=>window.observed[i],k))
   const s=await peek()
   const a=s.meter.ear
   assert(a && !a.guide && a.mark===0)
   const rec=render(wasm,bytes,seconds*sampleRate)
   console.log(name,s.tick,a.solo,a.yaw,rec.onset,rec.peak)
   assert.deepEqual(rec.onset,delay)
   assert.equal(await p.evaluate(()=>navigator.onLine),false)
   await writeFile(join(out,name+'.bin'),bytes)
   result.events.push({name,packet:digest(bytes),instant:s.tick,world:s.hash,ear:a,rate:sampleRate,onset:rec.onset,peak:rec.peak,frames:rec.samples,samples:rec.float32})
   clips.set(name,rec)
   await shot(name)
 }
 const turn=async d=>{
    const [x,y,w,h]=await p.evaluate(()=>[...window.infinity.game.spot('knock-map')])
    const apply=async(type,f)=>touch.send('Input.dispatchTouchEvent',{type,touchPoints:type==='touchEnd'?[]:[{x:x+w*f,y:y+h/2,id:1}]})
    const old=(await peek()).meter.ear.yaw
    await apply('touchStart',.5-d*.25)
    await apply('touchMove',.5+d*.25)
    await p.waitForFunction(v=>JSON.parse(window.infinity.game.peek()).meter?.ear?.yaw===v,old+90*d)
    await apply('touchEnd',0)
 }
 await press('knock-rows',.6,.3)
 await take('front',[1120,1120])
 await turn(1)
 await take('left-ear',[1120,1145])
 await turn(-1)
 await take('back-to-front',[1120,1120])
 await turn(-1)
 await take('right-ear',[1145,1120])
 await turn(1)
 await take('centre',[1120,1120])
 await press('knock-rows',.6,.5)
 await take('behind',[1120,1120])
 assert(clips.get('front').peak[0]>2*clips.get('behind').peak[0])
 await press('knock-rows',.6,.5)
 await take('short',[0,0])
 await press('knock-speed')
 await press('knock-fire')
 await take('short-slow',[0,0],4)
 assert(result.events.every(e=>e.instant===before.tick&&e.world===before.hash))
 await press('knock-back')
 for(const [i,j] of [[0,3],[2,1]]) {
   await press('ruler-port:'+i)
   await press('ruler-port:'+j)
   await press('ruler-knock')
   await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear?.mark===0)
   if(i===0) {
     await press('knock-fire')
     await take('disconnected',[0,0])
     assert.deepEqual((await peek()).meter.ear.length,[0])
   }else{
     await press('knock-speed')
     await press('knock-fire')
     await take('long-slow',[0,0],4)
     const ear=(await peek()).meter.ear
     assert.deepEqual(ear.length.map(Math.round),[0,22,22,44,44])
     assert(Math.abs(ear.time.at(-1)*ear.stretch-1.45)<1e-7)
   }
   await press('knock-back')
 }
 assert.equal((await peek()).tick,before.tick+2)
 // Compare positions unresolved by the two oblique microphones, rotate
 // the far mouth into W, then navigate a blind trial using those same ears.
 // Only packets actually forwarded to the worklet enter these recordings.
 const saved=await peek()
 await press('ruler-knock')
 await press('sonar')
 await screen('sonar')
 await press('ear-stage:2')
 await press('ear-pick:6')
 await press('ear-pick:7')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).mask===192)
 const readings=[]
 const listen=async(name,row,key='ear-rail:'+row)=>{
   const k=result.events.length+readings.length
   if(key)await press(key)
   await p.waitForFunction(index=>window.observed.length>index,k)
   const command=Buffer.from(await p.evaluate(i=>window.observed[i],k))
   const view=await peek()
   const times=view.time[row]
   assert.equal(view.playing,row)
   assert.equal(view.mask,192)
   assert.equal(view.stage,2)
   assert.equal(await p.evaluate(()=>navigator.onLine),false)
   assert.equal(command.length,68)
   const rec=render(wasm,command,2*sampleRate)
   const [left,right]=times.slice(6).map(t=>t*240)
   assert.deepEqual(rec.onset,[Math.min(left,right+20),Math.min(left+20,right)])
   clips.set(name,rec)
   await writeFile(join(out,name+'.bin'),command)
   readings.push({name,row,view,rate:sampleRate,packet:digest(command),onset:rec.onset,peak:rec.peak,
     float32:rec.float32,frames:rec.samples})
   await shot(name)
   console.log(name,times.slice(6),rec.onset,rec.float32.slice(0,12))
 }
 await listen('twins-a',0)
 await listen('twins-b',1)
 assert.equal(readings[0].float32,readings[1].float32)
 await press('ear-change')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).unique)
 await listen('apart-a',0)
 await listen('apart-b',1)
 assert.deepEqual(readings[0].view.sites,readings[2].view.sites)
 assert.notEqual(readings[2].float32,readings[3].float32)
 // The entry button also emits a UI click in its packet. Press the
 // signal rail after entering to capture the unaccompanied record.
 await press('ear-hunt')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).hunt?.round===1)
 await listen('incoming',0)
 let step=0
 const first=readings[4].view
 // Locate the source by trying real points in the instrument. Don't read
 // a seed or inject any game state. At worst, 81 auditory comparisons.
 for(let i=0;i<81;i++){
   const q=await peek()
   if(q.time[0].every((t,k)=>t===q.time[1][k]))break
   // Traverse a reflected ternary Gray code starting from the origin.
   const sign=(j,n)=>Math.floor(n/3**(j+1))%2 ? -1 : 1
   let j=0
   while((i+1)%3**(j+1)===0 && j<3)j++
   const turns=sign(j,i)===1?1:2
   for(let pass=0;pass<turns;pass++){
     const before=(await peek()).sites[0][j]
     await press('ear-axis:'+j)
     await p.waitForFunction(([a,v])=>JSON.parse(window.infinity.game.peek()).sites[0][a]!==v,[j,before])
     step++
   }
 }
 await listen('answer',1,'ear-sound:1')
 assert.equal(readings[4].float32,readings[5].float32)
 await press('ear-check')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).hunt?.verdict===1)
 const found=await peek()
 assert.equal(found.hunt.attempts,1)
 assert.equal(found.book,first.book)
 await press('ear-leave')
 await press('ear-back')
 await screen('chamber')
 await press('knock-back')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).meter?.ear===null)
 const after=await peek()
 assert.equal(after.tick,saved.tick)
 assert.equal(after.hash,saved.hash)
 result.array={step,found,readings,track:await bundle('array.wav',readings.map(r=>r.name))}
 assert.deepEqual(result.errors,[])
 result.tracks=[await bundle('stereo.wav',['left-ear','front','right-ear']),await bundle('gates.wav',['short-slow','disconnected','long-slow']),await bundle('range.wav',['front','behind'])]
 result.complete=true
 console.log(result.build,result.events.length,result.worklet)
} catch(e) {result.errors.push(String(e));await shot('failure');throw e} finally{
 await writeFile(join(out,'capture.json'),JSON.stringify(result,null,2)+'\n')
 await browser.close()
}
