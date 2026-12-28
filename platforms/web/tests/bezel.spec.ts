import { expect, test } from '@playwright/test'
import { Game } from './game'
import { tune } from './clock'

type Watch = {
  stage:number; clock:number; running:boolean; judged:boolean; book:number; solved:boolean
  rays:boolean[]; errors:number[]; arrivals:number[]; lag:number; dial:number[]
  help:boolean; cabin:boolean; eye:number[]; solar:number; seconds:number; probe:Station|null
}
const read=(g:Game)=>g.peek() as unknown as Promise<Watch>
const check=(g:Game,v:Partial<Watch>)=>expect.poll(()=>read(g)).toMatchObject(v)
const fields=['echo-probe','echo-back','echo-help','echo-room:0','echo-room:1','echo-room:2','echo-seek',
  'echo-dec:0','echo-dial:0','echo-inc:0','echo-reset','echo-eye','echo-fire']
async function table(g:Game) {
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:4')
  await expect.poll(async ()=>(await g.peek()).scene).toBe('feast')
  await g.fits(['photon-clock','back','menu','lever'])
}
async function enter(g:Game) {
  await g.tap('photon-clock')
  await g.reaches('bezel')
  await check(g,{solar:400,judged:false})
}

test('归光钟 · 同一黑洞的发射台与舷窗 @layout @gpu', async ({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await table(g)
  await enter(g)
  await g.fits(fields)
  await check(g,{stage:0,dial:[48,1,0],book:0,solved:false})
  const seconds=2*4*Math.PI**2*400*31557600/(63241.077*.01)**3
  expect((await read(g)).seconds).toBeCloseTo(seconds,6)
  await g.capture('one-turn')
  await g.tap('echo-room:2')
  await check(g,{stage:2,dial:[165,33,60]})
  await g.fits([...fields,'echo-dec:1','echo-dial:1','echo-inc:1','echo-dec:2','echo-dial:2','echo-inc:2'])
  await g.tap('echo-inc:2')
  await check(g,{dial:[165,33,61]})
  await g.tap('echo-seek')
  await expect.poll(async ()=>(await read(g)).clock).toBeGreaterThan(4)
  const before=await read(g)
  await g.capture('double-turn')
  await g.tap('echo-help')
  await check(g,{help:true})
  await g.capture('clock-guide')
  await g.tap('echo-back')
  await g.tap('echo-eye')
  await check(g,{cabin:true,clock:before.clock})
  await g.fits(['echo-tilt','echo-close'])
  await g.capture('clock-lens')
  if(browserName==='chromium' && info.project.name!=='desktop'){
    const s=await g.spot('echo-tilt')
    await g.drag([s.x+s.w*.44,s.y+s.h*.6],[s.x+s.w*.59,s.y+s.h*.46],150)
    await expect.poll(async ()=>(await read(g)).eye).not.toEqual(before.eye)
    await g.capture('clock-pan')
  }
  await g.tap('echo-close')
  await check(g,{cabin:false,running:false,clock:before.clock,judged:false,book:0})
  await g.tap('echo-reset')
  await check(g,{clock:0})
  await g.tap('echo-back')
  await g.reaches('sandbox')
  expect((await g.peek()).scene).toBe('feast')
  g.clean()
})

test('归光钟 · 迟一格仍命中，三次校准后从十六字节复算 @expedition', async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await table(g)
  await enter(g)
  for(const [stage,row] of [[99,1,0],[165,32,61],[292,35,116]].entries()){
    await check(g,{stage,book:stage})
    for(const [i,n] of row.entries()) await tune(g,i,n)
    await check(g,{dial:row,solved:true,judged:false,book:stage})
    if(stage===2){
      await g.tap('echo-inc:2')
      await check(g,{dial:[292,35,117],rays:[true,true],solved:false})
      expect(Math.abs((await read(g)).lag)).toBeGreaterThan(.125)
      await g.tap('echo-seek')
      await g.tap('echo-fire')
      await check(g,{judged:true,book:2,running:false})
      await g.capture('out-of-sync')
      await g.tap('echo-dec:2')
      await check(g,{solved:true,judged:false,clock:0})
    }
    await g.tap('echo-fire')
    await check(g,{judged:true,book:stage+1,running:false})
    expect(Math.abs((await read(g)).lag)).toBeLessThanOrEqual(.125)
    await g.capture('received-'+stage)
    if(stage<2) await g.tap('echo-fire')
  }
  expect(await page.evaluate(async()=>{
    const s=(window as unknown as {infinity:{store:{get(k:string):Uint8Array;settled():Promise<boolean>}}}).infinity.store
    if(!await s.settled()) throw new Error('归光记录没有落盘')
    return Array.from(s.get('bezel'))
  })).toEqual([1,99,0,1,0,0,165,0,32,0,61,36,1,35,0,116])
  await page.reload()
  await g.ready()
  await g.reaches('home')
  // The overlay saved the actual sandbox before opening. A fresh world
  // would still be showing the scene chooser and could not reopen the clock.
  await g.tap('table')
  await g.reaches('sandbox')
  await enter(g)
  await check(g,{book:3,solved:true,dial:[99,1,0]})
  await g.tap('echo-room:2')
  await check(g,{book:3,solved:true,dial:[292,35,116],clock:0})
  g.clean()
})

type Station = {
  r:number
  rate:number|null
  passages:([number,number][]|null)[]
}

test('归光钟 · 拖动悬钟核对两束光的入环、出环和视界 @gpu @layout',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await table(g)
  await enter(g)
  await g.tap('echo-room:2')
  await check(g,{stage:2,dial:[165,33,60],book:0,probe:null})
  const before=await read(g)
  const plate=await g.spot('echo-probe')
  const x=plate.x+plate.w/2,y=plate.y+plate.h/2
  const pad=browserName==='chromium' && info.project.name!=='desktop'
    ? await page.context().newCDPSession(page) : null
  const move=async (r:number,start=false)=>{
    const px=x+plate.w*r/10
    if(pad) await pad.send('Input.dispatchTouchEvent',{type:start?'touchStart':'touchMove',touchPoints:[{id:1,x:px,y}]})
    else {
      await page.mouse.move(px,y)
      if(start) await page.mouse.down()
    }
    await expect.poll(async()=>Math.abs(((await read(g)).probe?.r??-1)-r)).toBeLessThan(.12)
    return (await read(g)).probe!
  }
  const inside=await move(.45,true)
  expect(inside).toMatchObject({rate:null,passages:[null,null]})
  await g.capture('no-static-clock')
  const inner=await move(1.3)
  expect(inner.passages).toEqual([null,null])
  expect(inner.rate).toBeCloseTo(Math.sqrt((1-1/inner.r)/.8),10)
  await g.capture('redshift')
  const ring=await move(3.6)
  expect(ring.rate).toBeGreaterThan(inner.rate!)
  expect(ring.rate).toBeCloseTo(Math.sqrt((1-1/ring.r)/.8),10)
  for(const j of [0,1]){
    const events=ring.passages[j]!
    const a=events[0]!, b=events[1]!
    expect(a[0]).toBeGreaterThan(0)
    expect(a[0]).toBeLessThan(b[0]!)
    expect(a[1]).toBeLessThan(b[1]!)
    const delay=j===0?0:before.dial[2]!/4
    expect(a[1]!+b[1]!).toBeCloseTo((before.arrivals[j]!+delay)*ring.rate!,9)
    const bearing=before.arrivals[j]!/Math.sqrt(.8*250)
    expect(a[0]!+b[0]!).toBeCloseTo(before.errors[j]!+(j===0?4*Math.PI+bearing:2*Math.PI-bearing),9)
  }
  await g.capture('ring-station')
  if(pad){
    await pad.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]})
    await pad.detach()
  } else await page.mouse.up()
  await check(g,{probe:null,judged:false,running:false,book:0})
  expect(await read(g)).toEqual(before)
  await g.tap('echo-inc:2')
  await check(g,{dial:[165,33,61]})
  g.clean()
})
