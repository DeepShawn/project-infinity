import {writeFile} from 'node:fs/promises'
import {expect,test} from '@playwright/test'
import {Game} from './game'

type Flight = {
  room:number; aim:number[]; goals:number[]; delay:number; ends:number[]; mask:number
  neighbours:boolean[]; clock:number; flying:boolean; delivered:boolean
  inspecting:boolean; duration:number; moments:number[]; distances:number[]
  rain:boolean; pairs:number; ready:number; counts:number[]
  marked:boolean; solved:boolean; done:number; survey:number; lens:number; guide:boolean; scan:number[]
}
const controls=['shot-back','shot-help','shot-map','shot-lens','shot-nudge:0','shot-nudge:1',
  'shot-nudge:2','shot-nudge:3','shot-room:0','shot-room:1','shot-room:2','shot-fire']
const state=(g:Game)=>g.peek() as unknown as Promise<Flight>
const check=(g:Game,v:Partial<Flight>)=>expect.poll(()=>state(g)).toMatchObject(v)
async function enter(g:Game) {
  await g.tap('braid')
  await g.reaches('braid')
  await g.fits(['seam-go','phase-sea','sling'])
  await g.tap('sling')
  await g.reaches('sling')
}
async function aim(g:Game,x:number,y:number) {
  const r=await g.spot('shot-map')
  const u=r.x+r.w*(x+0.5)/41,v=r.y+r.h*(40.5-y)/41
  if (test.info().project.name==='desktop') await g.page.mouse.click(u,v)
  else await g.page.touchscreen.tap(u,v)
  await check(g,{aim:[x,y]})
}
test('一箭双界 · 速度图与入射角，单看另一条历史 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.fits(controls)
  await check(g,{room:0,aim:[20,20],goals:[2,2],delay:0,done:0,lens:0})
  await aim(g,40,0)
  await g.tap('shot-nudge:0')
  await g.tap('shot-nudge:3')
  await check(g,{aim:[39,1]})
  await g.tap('shot-room:1')
  await check(g,{room:1,goals:[10,11],delay:30,aim:[20,20]})
  await g.tap('shot-lens')
  await g.tap('shot-lens')
  await check(g,{lens:2})
  await aim(g,0,40)
  await g.fits(controls)
  await g.capture('two-fields')
  await g.tap('shot-help')
  await check(g,{guide:true})
  await g.spot('shot-resume')
  await g.capture('flight-guide')
  await g.tap('shot-resume')
  await check(g,{guide:false,aim:[0,40],lens:2})
  await g.tap('shot-back')
  await g.reaches('braid')
  g.clean()
})

test('一箭双界 · 方屏和横竖屏切换不改变选点，方向与发射键不相交',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('shot-room:2')
  await aim(g,21,34)
  const sizes=[[390,390],[320,320],[300,540],[568,320],[844,390],[390,844]]
  for(const [width,height] of sizes){
    await page.setViewportSize({width,height})
    await g.settle(0.2)
    await check(g,{room:2,aim:[21,34],solved:false,marked:false})
    await g.capture('rotated-'+width+'-'+height)
    await g.fits(controls)
    await g.tap('shot-nudge:3')
    await check(g,{aim:[21,35],solved:true,marked:false})
    await g.tap('shot-nudge:2')
    await check(g,{aim:[21,34],done:0,marked:false})
  }
  g.clean()
})

test('一箭双界 · 小屏按住初速格，放大窗显示容差并跟随拖动',async({page,browserName},info)=>{
  test.slow()
  await page.setViewportSize({width:320,height:568})
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('shot-room:2')
  await check(g,{room:2})
  await expect.poll(async()=>(await state(g)).survey,{timeout:100000}).toBe(41*41)
  const r=await g.spot('shot-map')
  const client=browserName==='chromium'?await page.context().newCDPSession(page):null
  const place=async(i:number,j:number,start=false)=>{
    const x=r.x+r.w*(i+0.5)/41,y=r.y+r.h*(40.5-j)/41
    if(client)await client.send('Input.dispatchTouchEvent',{
      type:start?'touchStart':'touchMove',touchPoints:[{x,y,id:1}],
    })
    else {
      await page.mouse.move(x,y)
      if(start)await page.mouse.down()
    }
    await check(g,{aim:[i,j],marked:false,done:0})
  }
  // Sample the opposite third of the plot, away from the selected cells.
  // Both images have the same cursor column and a fully measured map.
  const sample=async(name:string)=>{
    await g.settle(0.14)
    const bytes=(await page.screenshot({path:info.outputPath(name+'.png')})).toString('base64')
    return page.evaluate(async({bytes,r})=>{
      const bitmap=await createImageBitmap(new Blob([Uint8Array.from(atob(bytes),c=>c.charCodeAt(0))]))
      const canvas=document.createElement('canvas')
      canvas.width=bitmap.width; canvas.height=bitmap.height
      const c=canvas.getContext('2d')!
      c.drawImage(bitmap,0,0)
      bitmap.close()
      const sx=canvas.width/innerWidth,sy=canvas.height/innerHeight
      const d=c.getImageData(r.x*sx,(r.y+0.1*r.h)*sy,0.35*r.w*sx,r.h*0.8*sy).data
      let red=0,lit=0
      for(let k=0;k<d.length;k+=4){
        if(d[k]>160&&d[k]>1.65*d[k+1]&&d[k+1]<153) red++
        if(d[k]+d[k+1]+d[k+2]>470) lit++
      }
      return {red,lit}
    },{bytes,r})
  }
  await place(33,18,true)
  await place(21,34)
  await check(g,{solved:false,mask:3})
  const miss=await sample('margin-miss')
  await place(21,35)
  await check(g,{solved:true,mask:3})
  const hit=await sample('margin-hit')
  if(client) {
    await client.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    await client.detach()
  } else await page.mouse.up()
  const up=await sample('margin-up')
  expect(miss.red).toBeGreaterThan(hit.red+4)
  expect(hit.lit).toBeGreaterThan(up.lit+60)
  await check(g,{aim:[21,35],done:0,marked:false,delivered:false})
  g.clean()
})

test('一箭双界 · 横拖圆盘对照两份星历，查看终点不会写入过关记录',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  const scan=async (to:number)=>{
    const rect=await g.spot('shot-lens')
    const point=(fraction:number):[number,number]=>[rect.x+rect.w*fraction,rect.y+rect.h/2]
    const start=point(0.35),end=point(to)
    if(browserName==='chromium')await g.drag(start,end)
    else {
      // Playwright exposes raw touch movement only on Chromium. On WebKit
      // check pointer dragging as well as touch taps on the same canvas.
      await page.mouse.move(...start)
      await page.mouse.down()
      await page.mouse.move(...end,{steps:5})
      await page.mouse.up()
    }
    await check(g,{inspecting:true,delivered:false,flying:false,lens:0,done:0,marked:false})
    await expect.poll(async()=>{
      const s=await state(g)
      return s.clock/s.duration
    }).toBeCloseTo(Math.max(0,Math.min(1,to)),2)
    return state(g)
  }
  await g.tap('shot-room:1')
  await aim(g,14,20)
  await check(g,{solved:true,delay:30})
  const halfway=await scan(0.65)
  expect(halfway.moments[1]-halfway.moments[0]).toBeCloseTo(30,6)
  const arrived=await scan(1.035)
  expect(arrived.moments[0]).toBeCloseTo(43.116803,5)
  expect(arrived.moments[1]).toBeCloseTo(88.884701,5)
  await g.capture('two-clocks')
  const start=await scan(-0.035)
  expect(start.moments).toEqual([0,30])
  await g.tap('shot-lens')
  await check(g,{inspecting:true,clock:0,lens:1})
  await g.tap('shot-room:2')
  await aim(g,0,40)
  await check(g,{inspecting:false,lens:0})
  const contact=await scan(1.035)
  expect(contact.ends).toEqual([-1,10])
  expect(contact.distances[0]).toBeCloseTo(0.16,8)
  await g.capture('contact')
  await g.tap('shot-back')
  await g.reaches('braid')
  await g.tap('sling')
  await g.reaches('sling')
  await check(g,{room:0,done:0,clock:0,inspecting:false})
  g.clean()
})

test('一箭双界 · 两次发射和十字容差，重新载入七字节的三条发射记录 @expedition',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await aim(g,29,20)
  await check(g,{solved:true,marked:false,mask:3,ends:[2,2]})
  await g.tap('shot-fire')
  await check(g,{delivered:true,marked:true,done:1,flying:false})
  await g.capture('joint')
  await g.tap('shot-room:1')
  await aim(g,14,20)
  await check(g,{solved:true,marked:false,mask:3,ends:[10,11]})
  await g.tap('shot-fire')
  await check(g,{delivered:true,marked:true,done:2})
  await g.capture('delayed')
  await g.tap('shot-room:2')
  await aim(g,21,34)
  await check(g,{room:2,mask:3,ends:[11,1],solved:false,delay:45})
  // Both centres hit. A neighbouring velocity misses at least one gate.
  expect((await state(g)).neighbours).toContain(false)
  await g.tap('shot-fire')
  await check(g,{delivered:true,marked:false,done:2})
  await g.capture('thin')
  await g.tap('shot-nudge:3')
  await check(g,{aim:[21,35],neighbours:[true,true,true,true],mask:3,solved:true,marked:false})
  await g.tap('shot-fire')
  await check(g,{delivered:true,done:3,marked:true})
  await expect.poll(async()=>(await state(g)).survey,{timeout:100000}).toBe(41*41)
  await g.capture('cross')
  expect(await page.evaluate(async()=>{
    const s=(window as unknown as {infinity:{store:{get(k:string):Uint8Array;settled():Promise<boolean>}}}).infinity.store
    if(!await s.settled()) throw new Error('发射记录没有落盘')
    return Array.from(s.get('sling'))
  })).toEqual([1,29,20,14,20,21,35])
  await page.reload()
  await g.ready()
  await enter(g)
  await check(g,{room:0,aim:[29,20],done:3,marked:true})
  await g.tap('shot-room:2')
  await check(g,{aim:[21,35],solved:true,marked:true})
  g.clean()
})

test('双界星谱 · 长按试射星雨，拖回发射前，比较窄带与宽带后再计分 @expedition @gpu',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('shot-room:2')
  await aim(g,25,17)
  const client=browserName==='chromium'?await page.context().newCDPSession(page):null
  const hold=async(abort=false)=>{
    const f=await g.spot('shot-fire')
    const x=f.x+f.w/2,y=f.y+f.h/2
    if(client)await client.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:1}]})
    else {await page.mouse.move(x,y);await page.mouse.down()}
    await g.settle(0.53)
    if(abort)await g.capture('rain-hold')
    if(client)await client.send('Input.dispatchTouchEvent',{type:abort?'touchCancel':'touchEnd',touchPoints:[]})
    else {
      if(abort)await page.mouse.move(f.x-48,y-64,{steps:5})
      await page.mouse.up()
    }
  }
  await hold(true)
  await g.settle(0.1)
  await check(g,{rain:false,flying:false,done:0,marked:false,aim:[25,17]})
  await hold()
  const finished=async(n:number,counts:number[])=>check(g,{rain:true,flying:false,delivered:false,
      marked:false,done:0,pairs:n,ready:n,counts})
  await finished(81,[45,45,9])
  expect((await state(g)).clock).toBeCloseTo(87.94,1)
  await g.capture('rain-fault')
  const scrub=async(t:number)=>{
    const r=await g.spot('shot-lens')
    const a:[number,number]=[r.x+0.23*r.w,r.y+0.5*r.h]
    const b:[number,number]=[r.x+t*r.w,a[1]]
    if(client)await g.drag(a,b)
    else {await page.mouse.move(...a);await page.mouse.down();await page.mouse.move(...b,{steps:6});await page.mouse.up()}
    await expect.poll(async()=>{const s=await state(g);return s.clock/s.duration}).toBeCloseTo(Math.max(t,0),2)
  }
  await scrub(-0.02)
  await check(g,{clock:0,rain:true,inspecting:true,counts:[0,0,0],delivered:false,done:0})
  await scrub(0.48)
  await check(g,{rain:true,inspecting:true,done:0,delivered:false,marked:false})
  await g.capture('rain-spread')
  await g.tap('shot-help')
  await check(g,{guide:true,inspecting:true,rain:true})
  await g.tap('shot-resume')
  await g.tap('shot-room:0')
  await aim(g,0,40)
  await check(g,{rain:false,ready:0,pairs:0,inspecting:false})
  await hold()
  await finished(25,[0,0,0])
  await g.capture('rain-corner')
  await g.tap('shot-room:2')
  await aim(g,21,35)
  await hold()
  await finished(81,[81,81,81])
  await g.capture('rain-wide')
  await g.tap('shot-fire')
  await check(g,{rain:false,delivered:true,marked:true,done:1,pairs:0})
  if(client)await client.detach()
  g.clean()
})

test('双界星谱 · 实际提交十一条带，读回合成图，回落省电仍能发射 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await aim(g,29,20)
  await check(g,{scan:[0,0],mask:3,marked:false})
  await expect.poll(async()=>(await state(g)).survey,{timeout:130000}).toBe(41*41)
  const sample=await page.evaluate(async gpu=>{
    type Renderer={quality(q:number):void;picture():Promise<Uint8Array>;peek():string}
    const app=(window as unknown as {infinity:{game:Renderer}}).infinity.game
    const drawing=()=>JSON.parse(app.peek()) as Flight
    const progress:number[][]=[]
    // Submit the readbacks from a single JS task. The software adapter
    // can take >100 ms for most real frames, activating Low before
    // strip five. This checks actual compute results, not frame rate.
    app.quality(1)
    const observing:Promise<Uint8Array>[]=[]
    for(let n=0;n<(gpu?12:1);n++){
      observing.push(app.picture())
      progress.push(drawing().scan)
    }
    app.quality(0)
    const low=app.picture()
    const fallback=drawing()
    const shown=(await Promise.all(observing)).at(-1)!
    const base=await low
    const {width,height}=document.querySelector<HTMLCanvasElement>('#view')!
    if(shown.length!==width*height*4||base.length!==shown.length) throw new Error('星谱读回失败')
    const c=document.createElement('canvas')
    c.width=width
    c.height=height
    c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(shown),width,height),0,0)
    let delta=0
    for(let i=0;i<base.length;i+=4){
      const diff=Math.abs(base[i]-shown[i])+Math.abs(base[i+1]-shown[i+1])+Math.abs(base[i+2]-shown[i+2])
      if(diff>=14) delta++
    }
    return {progress,fallback,delta,data:c.toDataURL().split(',')[1]}
  },g.webgpu)
  await writeFile(info.outputPath('spectrum-readback.png'),Buffer.from(sample.data,'base64'))
  await info.attach('strips.json',{body:JSON.stringify({scan:sample.progress,changed:sample.delta}),contentType:'application/json'})
  if(g.webgpu){
    expect(sample.progress).toEqual(Array.from({length:12},(_,i)=>[Math.min(8*i,81),81]))
    expect(sample.delta).toBeGreaterThan(500)
  } else expect(sample.progress).toEqual([[0,0]])
  expect(sample.fallback).toMatchObject({aim:[29,20],scan:[0,0],mask:3,marked:false})
  await g.tap('shot-fire')
  await check(g,{mask:3,delivered:true,done:1,marked:true})
  g.clean()
})
