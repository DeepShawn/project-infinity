import {expect,test} from '@playwright/test'
import {Game} from './game'

type Flow = {knot:number, tick:number, counts:[number,number], result:number, held:number,
  note:string, axis:number[], zoom:number, area:number, surface:string}
const state = async(g:Game)=>await g.peek() as unknown as Flow
const play = ['back','flow-reset','flow-time','flow-next','flow-prev','flow-together','flow-apart']
const done = [...play.slice(0,5),'flow-then','flow-sail']
async function begin(g:Game){
  await g.reaches('home')
  await g.tap('prism-find')
  await g.fits(['prism-flow','prism-go','prism-close'])
  const chosen=await g.peek()
  expect(chosen.ready).toBe(true)
  await g.tap('prism-flow')
  await g.reaches('infall')
  await g.fits(play)
  const start=await state(g)
  expect(start).toMatchObject({knot:chosen.selected,surface:chosen.surface,tick:0,counts:[0,0],note:'',result:0})
  expect(start.area).toBeGreaterThan(0)
  return start
}
const answer=({counts:[x,y]}:Flow)=>x===6&&y===6 ? 1 : Math.min(x,y)<6&&Math.max(x,y)>6 ? 2 : 0
async function advance(g:Game,before:Flow){
  await g.tap('flow-next')
  await expect.poll(async()=>(await state(g)).tick).toBeGreaterThan(before.tick)
  const after=await state(g)
  expect(after.counts).not.toEqual(before.counts)
  for(const i of [0,1]){
    expect(after.counts[i]!).toBeGreaterThanOrEqual(before.counts[i]!)
    expect(after.counts[i]!).toBeLessThanOrEqual(12)
  }
  return after
}
async function solve(g:Game,start:Flow){
  let here=start
  for(let i=0;i<24&&!answer(here);i++)here=await advance(g,here)
  const choice=answer(here)
  expect(choice).not.toBe(0)
  await g.tap(choice===1?'flow-together':'flow-apart')
  await g.fits(done)
  const saved=await state(g)
  expect(saved).toMatchObject({...here,result:choice,held:here.tick})
  await g.capture('witness')
  const later=await advance(g,saved)
  expect(later.held).toBe(saved.tick)
  await g.tap('flow-then')
  await expect.poll(()=>state(g)).toEqual(saved)
  console.log('Infall',saved.knot,saved.area,saved.tick,saved.counts,saved.result)
  return saved
}

test('星河溯源 · 逐拍查看，答错后继续，保留证据 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const first=await begin(g)
  await g.settle()
  await g.capture('beginning')
  await g.tap('flow-apart')
  await expect.poll(async()=>(await state(g)).note).toContain('不到 6')
  const once=await advance(g,first)
  expect(once.note).toBe('')
  await g.tap('flow-prev')
  await expect.poll(()=>state(g)).toEqual(first)
  const result=await solve(g,first)
  await g.tap('flow-reset')
  await g.fits(play)
  expect(await state(g)).toEqual(first)
  await g.tap('back')
  await g.reaches('home')
  await g.fits(['prism-flow','prism-go'])
  expect(await g.peek()).toMatchObject({selected:result.knot,surface:result.surface})
  g.clean()
})

test('星河溯源 · 拨动进度，转动镜头不改变判定，循星出发',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const start=await begin(g)
  const line=await g.spot('flow-time')
  await page.touchscreen.tap(line.x+line.w/2,line.y+line.h/2)
  await expect.poll(async()=>Math.abs((await state(g)).tick-500)).toBeLessThan(9)
  const mid=await state(g)
  if(browserName==='chromium'){
    const v=page.viewportSize()!
    const c:[number,number]=[v.width/2,v.height/2]
    await g.drag(c,[c[0]-65,c[1]+28],80)
    await expect.poll(async()=>(await state(g)).axis).not.toEqual(mid.axis)
    await g.spread(c,42,69,130)
    await expect.poll(async()=>(await state(g)).zoom).toBeGreaterThan(1.03)
    expect(await state(g)).toMatchObject({tick:mid.tick,counts:mid.counts,surface:start.surface})
  }
  await g.capture('turn')
  await g.tap('flow-reset')
  await expect.poll(()=>state(g)).toEqual(start)
  const result=await solve(g,start)
  await g.tap('flow-sail')
  await g.reaches('explore')
  const stages=new Set()
  await expect.poll(async()=>{
    const a=await g.peek()
    stages.add(a.stage)
    return a.surface===result.surface&&a.feet&&!a.flying
  },{timeout:320_000,intervals:[160,300,480]}).toBe(true)
  expect(stages.size).toBeGreaterThanOrEqual(3)
  await g.settle()
  await g.capture('planet')
  g.clean()
})
