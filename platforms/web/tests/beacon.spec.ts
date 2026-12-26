import { expect, test } from '@playwright/test'
import { Game } from './game'

type Status = {
  leg:number, starts:number[], depart:number, now:number, step:number, tick:number, index:number,
  range:[number,number], moving:boolean, paused:boolean, stopped:boolean, block:string,
  arrival:number, tide:number, bed:number, light:number, focus:boolean,guide:boolean,ready:boolean,tiles:number
}
const read=async(g:Game)=>await g.peek() as unknown as Status
const expectNow=(g:Game)=>expect.poll(()=>read(g),{timeout:90_000})
const controls=['back','beacon-guide','beacon-zoom','beacon-time','beacon-less','beacon-more','beacon-sail']

async function go(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('beacon')
  await g.reaches('beacon')
  await g.spot('beacon-sail')
}
async function at(g:Game,target:number,drag=false) {
  const box=await g.spot('beacon-time')
  const w=await read(g)
  const [a]=w.range
  const x=(t:number)=>box.x+box.w*((t-a)/(810-a))
  const y=box.y+box.h*0.45
  if(drag) await g.drag([x(w.depart),y],[x(target),y])
  else await g.page.touchscreen.tap(x(target),y)
  await expect.poll(async()=>Math.abs((await read(g)).depart-target)).toBeLessThanOrEqual(2)
  for(let i=0;i<2;i++){
    const t=(await read(g)).depart
    if(t===target)break
    await g.tap(t<target?'beacon-more':'beacon-less')
    await expect.poll(async()=>(await read(g)).depart).not.toBe(t)
  }
  await expectNow(g).toMatchObject({depart:target,stopped:false,moving:false})
}

test('从镜滩到灯塔的实测海图、图例与跟随镜头 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['back','loom','beacon','enter','maze',...Array.from({length:18},(_,i)=>'room:'+i)])
  await g.capture('atlas')
  await g.tap('beacon')
  await g.reaches('beacon')
  await g.fits(controls)
  await expectNow(g).toMatchObject({leg:0,depart:680,now:2720,block:'flood',moving:false,ready:true,tiles:64})
  await g.settle(0.35)
  await g.capture('shoal')
  await g.tap('beacon-guide')
  await expectNow(g).toMatchObject({guide:true})
  await g.fits(['beacon-close'])
  await g.capture('guide')
  await g.tap('beacon-close')
  await g.tap('beacon-zoom')
  await expectNow(g).toMatchObject({focus:true,guide:false})
  await g.settle(0.9)
  await g.capture('headland')
  await g.tap('beacon-less')
  await expectNow(g).toMatchObject({depart:679})
  await g.tap('back')
  await g.reaches('atlas')
  g.clean()
})

test('跟潮取镜、碰桥倒行、撤段、离线点灯和探访原址 @expedition',async({page,browserName,context},info)=>{
  test.setTimeout(540_000)
  const g=await new Game(page,info).open('&sw=1')
  await go(g)
  await expectNow(g).toMatchObject({ready:true})
  await at(g,420,browserName==='chromium')
  await expectNow(g).toMatchObject({block:'clear'})
  await g.capture('low-water')
  await g.tap('beacon-sail')
  await expectNow(g).toMatchObject({leg:1,starts:[420,0,0],index:60,depart:435,block:'ground'})
  await g.fits([...controls,'beacon-undo'])
  await g.tap('beacon-undo')
  await expectNow(g).toMatchObject({leg:0,depart:420,starts:[0,0,0]})
  await g.tap('beacon-sail')
  await expectNow(g).toMatchObject({leg:1,depart:435})
  await at(g,712)
  await expectNow(g).toMatchObject({block:'arch'})
  const prediction=(await read(g)).tick
  await g.tap('beacon-sail')
  await expectNow(g).toMatchObject({leg:1,now:prediction,stopped:true,block:'arch',starts:[420,0,0]})
  await g.fits(['beacon-backtime','beacon-undo','beacon-sail','beacon-time','beacon-zoom'])
  await g.capture('collision')
  await g.tap('beacon-backtime')
  await expectNow(g).toMatchObject({paused:true,moving:true,now:prediction-20})
  await g.capture('before-arch')
  await g.tap('beacon-undo')
  await at(g,687)
  await expectNow(g).toMatchObject({block:'clear'})
  await g.tap('beacon-sail')
  await expectNow(g).toMatchObject({leg:2,depart:702,starts:[420,687,0]})
  await g.tap('back')
  await g.reaches('atlas')
  if(browserName==='chromium'){
    await page.waitForFunction(()=>navigator.serviceWorker.controller?.state==='activated')
    await context.setOffline(true)
    // Some Chromium builds keep reporting onLine on an emulated offline
    // reload. Verify the navigation's actual responder, then the saved leg.
    const document = await page.reload()
    expect(document?.fromServiceWorker()).toBe(true)
    await page.waitForFunction(() => ((window as unknown as { infinity?: { frames: number } }).infinity?.frames ?? 0) > 2, undefined, { timeout: 60_000 })
    await go(g)
  }else{
    await g.tap('beacon')
    await g.reaches('beacon')
  }
  await expectNow(g).toMatchObject({leg:2,starts:[420,687,0],ready:true})
  for(const [when,block] of [[738,'sun'],[761,'dark'],[746,'clear']] as const){
    await at(g,when)
    await expectNow(g).toMatchObject({block})
  }
  await g.capture('return')
  await g.tap('beacon-sail')
  await expectNow(g).toMatchObject({leg:3,starts:[420,687,746],index:0,now:3104})
  const last=await read(g)
  expect(last.light).toBeGreaterThanOrEqual(0)
  expect(last.light).toBeLessThan(Math.sin(Math.PI/45))
  expect(last.tide-last.bed).toBeGreaterThan(1.5)
  await g.fits(['back','beacon-guide','beacon-zoom','beacon-land','beacon-undo'])
  await g.capture('lit')
  await g.tap('beacon-land')
  await g.reaches('explore')
  await expect.poll(()=>g.peek(), {timeout:90_000}).toMatchObject({beacon:true, name:'岫舟丙', feet:true, solid:true})
  const first = Number((await g.peek()).tide)
  expect(Math.abs(first-last.tide)).toBeLessThan(0.45)
  await g.settle(1.5)
  expect(Number((await g.peek()).tide)).toBeGreaterThan(first)
  await g.capture('visit')
  await g.tap('back')
  await g.reaches('beacon')
  await expectNow(g).toMatchObject({leg:3,now:3104})
  await g.tap('beacon-undo')
  await expectNow(g).toMatchObject({leg:2,depart:746,starts:[420,687,0]})
  await context.setOffline(false)
  g.clean()
})
