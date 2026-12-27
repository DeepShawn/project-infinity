import {expect, test, type Page} from '@playwright/test'
import {Game} from './game'

type Point=[number,number,number]
type MapState={points:Point[], count:number, selected:number, ready:boolean, planet:string, surface:string, failed:boolean, distance:number}
type Trip={name:string, surface:string, stage:string, flying:boolean, feet:boolean}
const map=async(g:Game)=>await g.peek() as unknown as MapState
const route=async(g:Game)=>await g.peek() as unknown as Trip
const main=['inbox','letter','harbor','set','explore','rooms','studio','table']
const original=async(page:Page)=>page.evaluate(()=>{
  const w=window as unknown as {infinity:{store:{get(k:string):Uint8Array|undefined}}}
  return Array.from(w.infinity.store.get('explore')??[])
})
async function ready(g:Game){
  await g.reaches('home')
  await g.fits([...main,'prism-find'])
  await g.settle(0.5)
  expect((await map(g)).points.length).toBeGreaterThanOrEqual(2)
}
async function chart(g:Game){
  await expect.poll(async()=> (await map(g)).ready,{timeout:90_000}).toBe(true)
  await g.fits([...main,'prism-go','prism-close'])
  const q=await map(g)
  expect(q.failed).toBe(false)
  expect(q.planet.length).toBeGreaterThan(0)
  return q
}

test('首页星图 · 星点对应镜头里实际的星系团 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await ready(g)
  await g.capture('dial')
  const point=(await map(g)).points[0]!
  if(info.project.name==='desktop')await page.mouse.click(point[1],point[2])
  else await page.touchscreen.tap(point[1],point[2])
  const picked=await chart(g)
  expect(picked.selected).toBe(point[0])
  await g.capture('destination')
  await g.tap('prism-close')
  await expect.poll(async()=> (await map(g)).selected).toBe(-1)
  await g.tap('prism-find')
  await chart(g)
  await g.tap('prism-close')
  await g.fits([...main,'prism-find'])
  g.clean()
})

test('转动星图再出发，抵达同名地表并保留原来的探索 @expedition',async({page,browserName},info)=>{
  test.slow()
  test.skip(browserName!=='chromium','使用 Chromium 调试协议发送双指输入')
  const g=await new Game(page,info).open()
  await ready(g)
  // Save a genuine position via the ordinary entrance.
  await g.tap('explore')
  await g.reaches('explore')
  await g.settle(1.2)
  await g.tap('back')
  await ready(g)
  const first=await original(page)
  expect(first.length).toBeGreaterThan(40)
  const v=page.viewportSize()!
  const center:[number,number]=[v.width/2,v.height/2]
  const before=await map(g)
  await g.drag(center,[center[0]-84,center[1]+28],120)
  await g.spread(center,45,76,120)
  await g.settle()
  const after=await map(g)
  expect(after.selected).toBe(-1)
  expect(after.points).not.toEqual(before.points)
  expect(after.distance).toBeLessThan(before.distance*0.96)
  await g.tap('prism-find')
  const picked=await chart(g)
  expect(picked.surface).not.toBe('0000000000000000')
  await g.tap('prism-go')
  await g.reaches('explore')
  const seen=new Set<string>()
  await expect.poll(async()=>{
    const q=await route(g)
    seen.add(q.stage)
    return q.feet && !q.flying && q.surface===picked.surface
  },{timeout:320_000,intervals:[150,300,480]}).toBe(true)
  const end=await route(g)
  expect(end.name).toBe(picked.planet)
  expect(seen.size).toBeGreaterThanOrEqual(3)
  console.log('landfall',picked.selected,picked.planet,picked.surface,[...seen])
  await g.settle(1)
  await g.capture('there')
  expect(await original(page)).toEqual(first)
  // Even a fresh sky chosen mid-trip must not replace the personal one.
  await g.tap('menu')
  await g.tap('tab:2')
  await g.tap('chance')
  await expect.poll(async()=> (await route(g)).feet).toBe(false)
  await g.settle()
  await g.tap('back')
  await ready(g)
  expect(await original(page)).toEqual(first)
  await page.reload()
  await g.ready()
  await ready(g)
  expect(await original(page)).toEqual(first)
  g.clean()
})
