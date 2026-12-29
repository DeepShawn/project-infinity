import {expect,test} from '@playwright/test'
import {Game} from './game'
import {rooms} from './room-data'
import {walk} from './walk'

type View = Awaited<ReturnType<Game['peek']>>
const controls=['back','step-back','step-next','replay','rate','show-step','take','scrub']
const paused={lesson:true,running:false,seeking:false,failed:false,until:-1}
async function pose(g:Game, state:View):Promise<View>{
  await expect.poll(()=>g.peek(), {timeout:30_000}).toMatchObject({...paused,...state})
  return g.peek()
}
async function begin(g:Game, index:number, capture=false){
  await g.tap('rooms')
  await g.reaches('atlas')
  if(index)await g.tap('room:'+index)
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(5)
  await g.tap('pause')
  if(capture){
    await g.fits(['m0','room-wiki','lesson','m1','m2','relay','m4'])
    await g.capture('practice')
  }else await g.spot('lesson')
  const own=await g.peek()
  expect(own).toMatchObject({level:rooms[index]!.level,paused:true,guest:false})
  await g.tap('lesson')
  await g.reaches('relay')
  const first=await pose(g,{level:own.level!,cue:0,ready:true})
  return {own,first}
}
async function handoff(g:Game, here:View){
  await g.tap('take')
  await g.reaches('chamber')
  await g.spot('m0')
  expect(await g.peek()).toMatchObject({paused:true,guest:true,level:here.level,tick:here.tick,
    held:here.held,hash:here.hash,lives:here.lives,done:false})
  const recursive=await g.page.evaluate(()=>{
    const {game}=(window as {infinity?: {game:{spot(id:string): Float32Array | undefined}}}).infinity!
    return !!game.spot('lesson')
  })
  expect(recursive).toBe(false)
}
async function original(g:Game, state:View, back='m4'){
  await g.tap(back)
  await g.reaches('chamber')
  await g.spot('lesson')
  expect(await g.peek()).toEqual(state)
  g.clean()
}

test('分步练习 · 看一步，再亲手拿起方块 @layout @gpu',async({page},info)=>{
  const g=await new Game(page,info).open()
  const {own,first}=await begin(g,0,true)
  expect(first).toMatchObject({stops:2,played:58,tick:58,held:false})
  await g.fits(controls)
  await g.capture('pick-up')
  await g.tap('show-step')
  const next=await pose(g,{cue:1,played:172,tick:172,held:true,ready:true})
  expect(next.hash).not.toEqual(first.hash)
  await g.capture('put-down')
  await g.tap('step-back')
  expect(await pose(g,{cue:0})).toEqual(first)
  await handoff(g,first)
  await g.capture('try')
  await g.tap('m0')
  await g.spot('pause')
  await g.capture('aim')
  const {width,height}=page.viewportSize()!
  if(info.project.name==='desktop')await page.mouse.click(width/2,height/2)
  else await page.touchscreen.tap(width/2,height/2)
  await expect.poll(()=>g.peek()).toMatchObject({paused:false,guest:true,held:true})
  await g.capture('mine')
  await g.tap('drop')
  await expect.poll(()=>g.peek()).toMatchObject({held:false})
  await g.tap('pause')
  await original(g,own)
})

test('分步练习 · 手动倒回分叉前，再看一步，接手同一个分支',async({page},info)=>{
  const g=await new Game(page,info).open()
  const {own,first}=await begin(g,9)
  expect(first).toMatchObject({stops:4,played:43,tick:43,lives:1})
  await g.tap('step-next')
  const before=await pose(g,{cue:1,played:164,tick:164,lives:1})
  await g.capture('cut')
  await g.tap('step-next')
  const after=await pose(g,{cue:2,played:454,tick:321,lives:2,ready:true})
  await g.tap('step-back')
  expect(await pose(g,{cue:1})).toEqual(before)
  await g.tap('rate')
  await g.tap('show-step')
  expect(await pose(g,{cue:2})).toEqual({...after,rate:2})
  await handoff(g,after)
  await original(g,own)
})

test('分步练习 · 从第一拍到解谜终点，再退回钟声之前',async({page},info)=>{
  const g=await new Game(page,info).open()
  const {own,first}=await begin(g,18)
  expect(first).toMatchObject({stops:2,played:0,tick:0})
  await g.tap('step-next')
  const last=await pose(g,{cue:1,tick:18})
  await g.tap('rate')
  await g.tap('rate')
  await g.tap('show-step')
  await pose(g,{cue:-1,done:true,verified:true,ready:false,rate:4})
  await g.spot('relay-start')
  await g.tap('step-back')
  expect(await pose(g,{cue:1})).toEqual({...last,rate:4})
  await g.tap('step-back')
  expect(await pose(g,{cue:0})).toEqual({...first,rate:4})
  await original(g,own,'back')
})

test('分步练习 · 第四个方向最后一个转身可接手，抵达后禁止接手',async({page},info)=>{
  const g=await new Game(page,info).open()
  const {own,first}=await begin(g,5)
  expect(Number(first.stops)).toBeGreaterThan(0)
  for(let i=1;i<Number(first.stops);i++){
    await g.tap('step-next')
    await pose(g,{cue:i,ready:true})
  }
  await g.capture('fourth')
  await g.tap('step-next')
  await pose(g,{cue:-1,verified:true,done:true,ready:false})
  await g.tap('relay-start')
  await pose(g,{played:0,ready:true})
  await original(g,own,'back')
})

test('分步练习 · 刻度中段独立通关后回到自己的原局',async({page,browserName},info)=>{
  const g=await new Game(page,info).open()
  const {own}=await begin(g,18)
  const s=await g.spot('scrub')
  await page.touchscreen.tap(s.x+s.w*.82,s.y+s.h*.5)
  await expect.poll(async()=>Number((await g.peek()).played)).toBeGreaterThan(240)
  const live=await pose(g,{cue:-1,ready:true})
  await handoff(g,live)
  await g.tap('m0')
  await g.spot('pause')
  await walk(g,browserName==='chromium')
  await g.spot('next')
  expect(await g.peek()).toMatchObject({guest:true,done:true})
  await g.capture('rehearsed')
  await original(g,own,'next')
})

test('分步练习 · 页面重载后续玩原局，不覆盖为练习',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(144)
  await g.tap('pause')
  await g.spot('lesson')
  const held=await g.peek()
  await g.tap('lesson')
  await g.reaches('relay')
  const first=await pose(g,{cue:0,tick:58})
  await handoff(g,first)
  await g.tap('m0')
  await g.spot('pause')
  await g.settle(.15)
  // The owner must already be stored. Do not deliver an artificial hide
  // event or give the page extra time to finish a write on unload.
  const slot = () => page.evaluate(() => Array.from(
    (window as unknown as { infinity: { store: { get(name:string):Uint8Array | undefined } } })
      .infinity.store.get('visit') ?? []
  ))
  const saved = await slot()
  expect(saved.length).toBeGreaterThan(0)
  await page.reload()
  await g.ready()
  expect(await slot()).toEqual(saved)
  await g.tap('resume')
  await g.reaches('chamber')
  await expect.poll(()=>g.peek()).toMatchObject({guest:false,level:held.level,held:false})
  expect(Number((await g.peek()).tick)).toBeGreaterThanOrEqual(Number(held.tick))
  g.clean()
})

test('分步练习 · 手册从逐关目录进入，可搜索金圈和我来试',async({page})=>{
  await page.goto('./wiki.html#room-index')
  await page.locator('#room-index a[href="#practice"]').click()
  await expect(page.locator('#practice h3')).toBeInViewport()
  await expect(page.locator('#practice ol li')).toHaveCount(3)
  await expect(page.locator('#practice li').nth(1)).toContainText('我来试')
  await page.locator('#q').fill('金圈 我来试')
  // Free text filters the articles. Only actual room names and station
  // numbers have a direct link. Enter scrolls to the first result.
  await expect(page.locator('article:visible')).toHaveCount(1)
  await expect(page.locator('#practice')).toBeVisible()
  await page.locator('#q').press('Enter')
  await expect(page.locator('#practice h3')).toBeInViewport()
  await page.locator('#practice a[href="#room-wake"]').click()
  await expect(page.locator('#room-wake h3')).toBeInViewport()
  await expect(page.locator('#room-wake .answer p')).toBeHidden()
})
