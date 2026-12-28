import {expect,test,type Page} from '@playwright/test'
import {Game} from './game'
import {readFile} from 'node:fs/promises'

type Paths={mark:number;solo:number;yaw:number;pan:number[];guide:boolean;length:number[];time:number[];image:number[];hops:number[];pulses:number;stretch:number}
type Frame={hash:string;tick:number;paused:boolean;meter:{ear:Paths|null;links:number[]}}
const current=async (g:Game)=>g.peek() as unknown as Promise<Frame>
const ear=async (g:Game)=>(await current(g)).meter.ear
const rows=async (g:Game)=>(await ear(g))?.length.map(v=>Number(v.toFixed(5)))
const fields=['knock-back','knock-guide','knock-map','knock-rows','knock-at','knock-minus','knock-plus','knock-speed','knock-fire']
async function station(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:17')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>(await current(g)).tick).toBeGreaterThan(4)
  await g.tap('ruler')
  await g.fits(['ruler-back','ruler-knock','ruler-help','ruler-port:0','ruler-stamp'])
}

test('叩门 · 比较一条回廊里不同的尺长和相同的到达时间 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await station(g)
  const before=await current(g)
  await g.tap('ruler-knock')
  await g.fits(fields)
  await expect.poll(()=>rows(g)).toEqual([0,8,8,16,16])
  const pulse=(await ear(g))!
  expect(pulse.mark).toBe(0)
  expect(pulse.hops).toEqual([0,1,1,2,2])
  expect(pulse.image.slice(1,3).sort((a,b)=>a-b)).toEqual([6,12])
  expect(pulse.time[1]).toBeCloseTo(8/343,9)
  await g.tap('knock-speed')
  await expect.poll(()=>ear(g)).toMatchObject({stretch:24})
  await g.tap('knock-fire')
  await expect.poll(()=>ear(g)).toMatchObject({pulses:1})
  await g.capture('short-loop')
  // The button is drawn without a built-in click sound. Check both its
  // centre text and gold paper, since an operable blank button also clicks.
  const region=await g.spot('knock-fire')
  const shot=(await readFile(info.outputPath(g.webgpu?'short-loop.webgpu.png':'short-loop.png'))).toString('base64')
  const ink=await page.evaluate(async({region:r,shot})=>{
    const img=await createImageBitmap(new Blob([Uint8Array.from(atob(shot),x=>x.charCodeAt(0))],{type:'image/png'}))
    const sx=img.width/innerWidth, sy=img.height/innerHeight
    const canvas=document.createElement('canvas')
    canvas.width=img.width
    canvas.height=img.height
    const c=canvas.getContext('2d')!
    c.drawImage(img,0,0)
    img.close()
    const pixels=c.getImageData((r.x+r.w*.25)*sx,(r.y+r.h*.27)*sy,r.w*sx*.50,r.h*sy*.46).data
    let text=0,paper=0
    for(let i=0;i<pixels.length;i+=4){
      if(pixels[i]!+pixels[i+1]!+pixels[i+2]!<300) text++
      if(pixels[i]!>170 && pixels[i+1]!>110 && pixels[i+2]!<165) paper++
    }
    return {text,paper,pixels:pixels.length/4}
  },{region,shot})
  await info.attach('caption.json',{body:JSON.stringify(ink),contentType:'application/json'})
  expect(ink.text).toBeGreaterThan(12)
  expect(ink.paper).toBeGreaterThan(ink.pixels/2)
  await g.tap('knock-guide')
  await expect.poll(()=>ear(g)).toMatchObject({guide:true})
  await g.capture('propagation')
  await g.tap('knock-back')
  await g.tap('knock-plus')
  await expect.poll(()=>ear(g)).toMatchObject({mark:1})
  await g.tap('knock-minus')
  await expect.poll(()=>ear(g)).toMatchObject({mark:0})
  await g.tap('knock-back')
  await expect.poll(()=>ear(g)).toBeNull()
  expect(await current(g)).toMatchObject({hash:before.hash,tick:before.tick,paused:true})
  g.clean()
})

type AudioWire={infinity:{voice:{state:string;send:(data:Uint8Array,lasting:boolean)=>void}};strikes:Uint8Array[]}
type Synth={start:(rate:number)=>void;inbox:(n:number)=>number;memory:WebAssembly.Memory;deliver:()=>void;render:(n:number)=>number}
async function listenForStrikes(page:Page){
  await page.waitForFunction(()=>(window as unknown as AudioWire).infinity.voice.state.endsWith('ready'))
  // Forward the original buffers to the running AudioWorklet. A second
  // instance of the shipped synthesizer renders just this strike, so the
  // chamber ambience cannot mask a missing or premature arrival.
  await page.evaluate(()=>{
    const link=window as unknown as AudioWire
    const device=link.infinity.voice
    const send=device.send.bind(device)
    link.strikes=[]
    device.send=(data,lasting)=>{
      if(!lasting && data[0]===2 && data[1]===10 && data[2]===9)link.strikes.push(data.slice())
      send(data,lasting)
    }
  })
}
async function rendered(page:Page,pulse:number,frames=3072,rate=48000){
  await page.waitForFunction(n=>(window as unknown as AudioWire).strikes.length>=n,pulse)
  return page.evaluate(async({pulse,frames,rate})=>{
    const bytes=(window as unknown as AudioWire).strikes[pulse-1]!
    const wasm=await WebAssembly.instantiate(await (await fetch('./wasm/audio.wasm')).arrayBuffer())
    const synth=wasm.instance.exports as unknown as Synth
    synth.start(rate)
    const inbox=synth.inbox(bytes.length)
    new Uint8Array(synth.memory.buffer,inbox,bytes.length).set(bytes)
    synth.deliver()
    const first=[-1,-1]
    let peak=0
    // Deliberately make 8 m straddle two (or more) real render blocks.
    for(let base=0;base<frames;base+=1024){
      const n=Math.min(1024,frames-base)
      const pos=synth.render(n)
      const output=new Float32Array(synth.memory.buffer,pos,n*2)
      for(let i=0;i<output.length;i++){
        const value=output[i]!
        if(!Number.isFinite(value))throw new Error('非有限的输出样本')
        peak=Math.max(peak,Math.abs(value))
        if(first[i%2]===-1 && value!==0) first[i%2]=base+Math.floor(i/2)
      }
    }
    return {at:Math.min(...first),first,peak,bytes:bytes.length,frames,rate}
  },{pulse,frames,rate})
}

test('叩门 · 横拖转头，声程不变，先听到的耳朵互换 @layout @gpu',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await station(g)
  const before=await current(g)
  await g.tap('ruler-knock')
  await g.fits(fields)
  const band=await g.spot('knock-rows')
  const circle=await g.spot('knock-map')
  const start=(await ear(g))!
  const front=start.image.indexOf(6)
  expect(start.yaw).toBe(0)
  expect(start.pan[front]).toBeCloseTo(0,6)
  const mouse=browserName==='webkit'||info.project.name==='desktop'
  const click:[number,number]=[band.x+band.w/2,band.y+band.h*(front+.5)/5]
  await listenForStrikes(page)
  if(info.project.name==='desktop') await page.mouse.click(...click)
  else await page.touchscreen.tap(...click)
  await expect.poll(()=>ear(g)).toMatchObject({yaw:0,solo:front+1,pulses:1})
  const turn=async(delta:number,yaw:number,pulses:number)=>{
    const y=circle.y+circle.h*.5
    const x=circle.x+circle.w*(delta>0 ? .25 : .75)
    const to=x+circle.w*delta*.5
    if(mouse){
      await page.mouse.move(x,y)
      await page.mouse.down()
      await page.mouse.move(to,y,{steps:8})
      await page.mouse.up()
    }else await g.drag([x,y],[to,y])
    await expect.poll(()=>ear(g)).toMatchObject({yaw,solo:front+1,pulses,length:start.length,image:start.image,time:start.time})
    const at=(await ear(g))!
    return {pan:at.pan[front],yaw,sample:await rendered(page,pulses)}
  }
  const left=await turn(1,90,2)
  await g.capture('turned-right')
  const middle=await turn(-1,0,3)
  const right=await turn(-1,-90,4)
  await g.capture('turned-left')
  expect(left.pan).toBeCloseTo(-1,6)
  expect(right.pan).toBeCloseTo(1,6)
  expect(middle.pan).toBeCloseTo(0,6)
  const t=Math.round(48000*8/343)
  const offset=Math.round(48000*.18/343)
  expect(left.sample.first).toEqual([t,t+offset])
  expect(middle.sample.first).toEqual([t,t])
  expect(right.sample.first).toEqual([t+offset,t])
  const otherRate=await rendered(page,4,2200,44100)
  const at=Math.round(44100*8/343)
  expect(otherRate.first).toEqual([at+Math.round(44100*.18/343),at])
  await g.tap('knock-back')
  await expect.poll(()=>ear(g)).toBeNull()
  expect(await current(g)).toMatchObject({hash:before.hash,tick:before.tick,paused:true})
  await info.attach('head.json',{body:JSON.stringify({mouse,left,middle,right,otherRate}),contentType:'application/json'})
  g.clean()
})

test('叩门 · 点读数单听两条等时不同尺长的声路，点圆图切回合听',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await station(g)
  const before=await current(g)
  await g.tap('ruler-knock')
  await g.fits(fields)
  await listenForStrikes(page)
  const band=await g.spot('knock-rows')
  const select=async(row:number,solo:number,pulses:number)=>{
    await page.touchscreen.tap(band.x+band.w*0.60,band.y+band.h*(row+0.5)/5)
    await expect.poll(()=>ear(g)).toMatchObject({mark:0,solo,pulses})
    return rendered(page,pulses)
  }
  const paths=(await ear(g))!
  expect(paths.solo).toBe(0)
  const near=paths.image.indexOf(6)
  const far=paths.image.indexOf(12)
  expect([near,far].sort()).toEqual([1,2])
  const quiet=await select(far,far+1,1)
  await g.capture('solo-far')
  const loud=await select(near,near+1,2)
  await g.capture('solo-near')
  const deadline=Math.round(48000*8/343)
  expect(quiet.first).toEqual([deadline,deadline])
  expect(loud.first).toEqual(quiet.first)
  expect(quiet.peak).toBeGreaterThan(.00001)
  expect(loud.peak).toBeGreaterThan(quiet.peak*1.5)
  await g.tap('knock-speed')
  await g.tap('knock-fire')
  await expect.poll(()=>ear(g)).toMatchObject({solo:near+1,pulses:3,stretch:24})
  const slow=await rendered(page,3,28000)
  expect(slow.at).toBe(Math.round(48000*24*8/343))
  await g.tap('knock-speed')
  const together=await select(near,0,4)
  expect(together.at).toBe(0)
  await g.tap('knock-map')
  await expect.poll(()=>ear(g)).toMatchObject({solo:1,pulses:5})
  const direct=await rendered(page,5)
  expect(direct.at).toBe(0)
  await g.tap('knock-map')
  await expect.poll(()=>ear(g)).toMatchObject({solo:0,pulses:6})
  await select(far,far+1,7)
  await g.tap('knock-plus')
  await expect.poll(()=>ear(g)).toMatchObject({solo:0,pulses:7,mark:1})
  await g.tap('knock-back')
  await expect.poll(()=>ear(g)).toBeNull()
  expect(await current(g)).toMatchObject({hash:before.hash,tick:before.tick,paused:true})
  await info.attach('solo.json',{body:JSON.stringify({quiet,loud,slow,together,direct,paths}),contentType:'application/json'})
  g.clean()
})

test('叩门 · 从真实音频指令读回首个采样点，拆开与重接改变回声',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await station(g)
  const before=await current(g)
  await g.tap('ruler-knock')
  await g.fits(fields)
  const line=await g.spot('knock-at')
  await page.touchscreen.tap(line.x+line.w*0.25,line.y+line.h*.5)
  await expect.poll(()=>rows(g)).toEqual([2,6,10,14,18])
  await listenForStrikes(page)
  await g.tap('knock-fire')
  await expect.poll(()=>ear(g)).toMatchObject({pulses:1})
  const sample=await rendered(page,1)
  expect(sample.at).toBe(Math.round(48000*2/343))
  expect(sample.peak).toBeGreaterThan(.00001)
  await g.capture('moving-source')
  await g.tap('knock-back')
  const wire=async(i:number,j:number)=>{
    await g.tap('ruler-port:'+i)
    await g.tap('ruler-port:'+j)
    await g.tap('ruler-knock')
    await g.spot('knock-fire')
  }
  await wire(0,3)
  await expect.poll(()=>rows(g)).toEqual([0])
  await g.capture('no-return')
  await g.tap('knock-back')
  await wire(2,1)
  await expect.poll(()=>rows(g)).toEqual([0,22,22,44,44])
  const after=await current(g)
  expect(after.tick).toBe(before.tick+2)
  expect(after.meter.links).toEqual([3,2,1,0])
  await g.capture('long-loop')
  await info.attach('arrivals.json',{body:JSON.stringify({sample,paths:after.meter.ear}),contentType:'application/json'})
  g.clean()
})
