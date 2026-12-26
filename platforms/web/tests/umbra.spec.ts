import {expect,test,type TestInfo} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'
import {editions} from './editions'

type Plate={
  ready:boolean,error:boolean,pair:boolean,time:number,mask:number,selected:number,
  captured:boolean,match:boolean,running:boolean,names:string[],works:number[],light:number[]
}
const read=async(g:Game)=>await g.peek() as unknown as Plate
const check=(g:Game)=>expect.poll(()=>read(g),{timeout:120_000})
const fields=['back','guide','east','mid','west','street','sky-time','sky-minus','sky-plus','sky-run']
async function enter(g:Game) {
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['back','loom','beacon','umbra','enter','maze',...Array.from({length:18},(_,i)=>'room:'+i)])
  await g.tap('umbra')
  await g.reaches('umbra')
  await check(g).toMatchObject({ready:true,error:false})
}

async function seek(g:Game,t:number,desktop=false){
  const b=await g.spot('sky-time')
  const x=(at:number)=>b.x+b.w*at/720
  const y=b.y+b.h/2
  if(desktop)await g.page.mouse.click(x(t),y)
  else await g.page.touchscreen.tap(x(t),y)
  await expect.poll(async()=>Math.abs((await read(g)).time-t),{timeout:30_000}).toBeLessThanOrEqual(2)
  for(let i=0;i<2;i++){
    const before=(await read(g)).time
    if(before===t)break
    await g.tap(before<t?'sky-plus':'sky-minus')
    await expect.poll(async()=>(await read(g)).time).not.toBe(before)
  }
  await check(g).toMatchObject({time:t,running:false})
}

// Count the unoccluded pixels inside each actual star disc. The angular
// calculation for the puzzle and the painted result have separate checks.
async function exposure(g:Game,info:TestInfo,tag:string){
  await g.settle()
  await g.capture(tag)
  const png=await readFile(info.outputPath(tag+(g.webgpu?'.webgpu':'')+'.png'))
  const boxes=await g.fits(['east','mid','west','street'])
  const visible=await g.page.evaluate(async({bytes,boxes})=>{
    const bitmap=await createImageBitmap(new Blob([Uint8Array.from(atob(bytes),x=>x.charCodeAt(0))]))
    const c=new OffscreenCanvas(bitmap.width,bitmap.height).getContext('2d')!
    c.drawImage(bitmap,0,0)
    const sx=bitmap.width/innerWidth,sy=bitmap.height/innerHeight
    const u=boxes[3].h/42
    return boxes.slice(0,3).map(b=>{
      const r=(b.h-90*u)*0.5
      const x=b.x+b.w*0.5, y=b.y+32*u+r, sr=0.64*r
      const x0=Math.floor((x-sr)*sx),y0=Math.floor((y-sr)*sy)
      const data=c.getImageData(x0,y0,Math.ceil(2*sr*sx)+2,Math.ceil(2*sr*sy)+2)
      let count=0,bright=0
      for(let j=0;j<data.height;j++)for(let i=0;i<data.width;i++){
        const dx=(x0+i+0.5)/sx-x,dy=(y0+j+0.5)/sy-y
        if(dx*dx+dy*dy>sr*sr)continue
        const k=4*(j*data.width+i)
        count++
        if(data.data[k]>174 && data.data[k+1]>93)bright++
      }
      return bright/count
    })
  },{bytes:png.toString('base64'),boxes})
  const expected=(await read(g)).light.map(v=>1-v)
  await info.attach(tag+'-observations',{body:JSON.stringify({visible,expected},null,2),contentType:'application/json'})
  for(const [i,v] of expected.entries())expect(Math.abs(visible[i]-v),tag+' lens '+i).toBeLessThan(0.055)
}

test('观测镜、多地月影和刻度 @layout @gpu',async({page},info)=>{
  test.setTimeout(390_000)
  const g=await new Game(page,info).open()
  await enter(g)
  await g.fits([...fields,'sky-book'])
  await check(g).toMatchObject({time:383,names:['科贡斯','娜玛港','苏玛'],pair:false,works:[1,1,0]})
  expect((await read(g)).light[2]).toBe(-1)
  await g.settle()
  await g.capture('lost')
  await g.tap('guide')
  await g.spot('back')
  await g.capture('guide')
  await g.tap('back')
  await g.tap('sky-book')
  await check(g).toMatchObject({pair:true,works:[1,3,2],mask:0})
  await g.tap('west')
  await check(g).toMatchObject({mask:4,selected:2})
  await g.fits([...fields,'sky-shot'])
  await seek(g,439,info.project.name==='desktop')
  await check(g).toMatchObject({match:true,captured:false})
  await exposure(g,info,'same-second')
  await g.tap('sky-plus')
  await check(g).toMatchObject({time:440,match:false})
  await g.tap('sky-run')
  await check(g).toMatchObject({running:true})
  await expect.poll(async()=>(await read(g)).time).toBeGreaterThan(443)
  await g.tap('sky-run')
  await check(g).toMatchObject({running:false})
  await seek(g,470,info.project.name==='desktop')
  await exposure(g,info,'returning')
  g.clean()
})

test('改写一城的过去，双史合拍，进城核实星仪，离线复算底片',async({page,context,browserName},info)=>{
  test.setTimeout(560_000)
  const server=await editions()
  try {
    const g=new Game(page,info)
    await page.goto(server.home+'?sw=1&tier=0&gpu=webgl')
    await g.ready()
    await enter(g)
    await g.tap('sky-book')
    await check(g).toMatchObject({pair:true,mask:0})
    await seek(g,439)
    await g.tap('sky-shot')
    await check(g).toMatchObject({captured:false,match:false})
    await g.tap('west')
    await g.tap('east')
    await check(g).toMatchObject({mask:5,match:false})
    expect((await read(g)).light[0]).toBe(-1)
    await g.tap('east')
    await g.tap('mid')
    await check(g).toMatchObject({mask:6,match:true})
    await g.tap('sky-minus')
    await g.tap('sky-shot')
    await check(g).toMatchObject({time:438,match:false,captured:false})
    await g.tap('sky-plus')
    await g.tap('sky-shot')
    await check(g).toMatchObject({time:439,match:true,captured:true,mask:6})
    const light=(await read(g)).light
    expect(light[0]).toBeCloseTo(.77363485,5)
    expect(light[1]).toBe(1)
    expect(light[2]).toBeCloseTo(.76735562,5)
    await g.tap('sky-plus')
    await g.fits([...fields,'sky-shot','sky-recall'])
    await g.tap('sky-recall')
    await check(g).toMatchObject({captured:true,time:439,light})
    await g.tap('west')
    await g.tap('west')
    await check(g).toMatchObject({mask:6,selected:2})
    await g.tap('street')
    await g.reaches('explore')
    await expect.poll(()=>g.peek(),{timeout:150_000}).toMatchObject({name:'苏玛',solid:true,feet:true,folk:{year:11760,signs:1,other:true,local:{i:41,here:true}}})
    await g.settle()
    await g.capture('observatory')
    await g.tap('back')
    await g.reaches('umbra')
    await check(g).toMatchObject({time:439,light,mask:6,captured:true})
    await page.waitForFunction(()=>navigator.serviceWorker.controller?.state==='activated')
    // WebKit's network emulation can stop a navigation before its worker
    // sees it. Disconnect the origin itself and audit any new requests.
    server.cut()
    if(browserName==='chromium')await context.setOffline(true)
    const res=await page.reload()
    expect(res?.status()).toBe(200)
    if(browserName==='chromium')expect(res?.fromServiceWorker()).toBe(true)
    await g.ready()
    await g.reaches('home')
    await enter(g)
    await check(g).toMatchObject({time:439,light,mask:6,match:true,captured:true})
    await g.capture('negative')
    expect(server.requests.filter(f=>!f.endsWith('sw.js')&&!f.endsWith('favicon.ico'))).toEqual([])
    // An automatic browser update check for the now disconnected worker may fail.
    expect(g.errors.filter(s=>!/service worker|sw\.js|Load failed|ERR_EMPTY_RESPONSE|network connection was lost/i.test(s))).toEqual([])
  } finally {server.close()}
})
