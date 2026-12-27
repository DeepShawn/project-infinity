import {expect,test} from '@playwright/test'
import {Game} from './game'
import {walk} from './walk'

type Route = {
  loaded:boolean; guide:boolean; inside:boolean; marks:boolean[]; point:number
  ticks:number[]; pose:number[]; pins:number; framed:boolean; hint:boolean
  gaps:number[]; ready:boolean; mark:number; crossings:number[]; chosen:number
}
const view=(g:Game)=>g.peek() as unknown as Promise<Route>
const wait=(g:Game,expected:Partial<Route>)=>expect.poll(()=>view(g)).toMatchObject(expected)
const deck=['seam-back','seam-guide','seam-go','seam-station:0','seam-station:1','seam-station:2']
const field=['seam-back','seam-guide','seam-orbit','seam-minus','seam-plus','seam-dial','seam-hint','seam-undo','seam-pin']

async function enter(g:Game){
  await g.tap('braid')
  await g.reaches('braid')
  await wait(g,{loaded:true,inside:false})
}

test('星路 · 标题打开旅途，选择一站后原路返回 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.fits(['set','letter','harbor','inbox','braid','rooms','table','explore','studio'])
  await g.capture('title')
  await enter(g)
  await wait(g,{marks:[false,false,false],point:-1})
  await g.fits(deck)
  // Station buttons settle before the 0.55 s transition veil clears.
  await g.settle()
  await g.capture('constellation')
  await g.tap('seam-guide')
  await wait(g,{guide:true})
  await g.capture('notice')
  await g.tap('seam-close')
  await g.tap('seam-station:1')
  await g.reaches('imprint')
  await expect.poll(()=>g.peek()).toMatchObject({index:0,count:0,mode:'puzzle'})
  await g.tap('back')
  await g.reaches('braid')
  await wait(g,{marks:[false,false,false],loaded:true})
  await g.tap('seam-back')
  await g.reaches('home')
  g.clean()
})

async function milestones(g:Game,touch:boolean){
  await g.tap('seam-go')
  await g.reaches('axiom')
  for(const point of [31,38,45]){
    await g.tap('proof-plus:1')
    await expect.poll(()=>g.peek()).toMatchObject({point})
  }
  await expect.poll(()=>g.peek()).toMatchObject({holds:false,tick:240})
  await g.tap('proof-verify')
  await g.tap('proof-next')
  await g.reaches('braid')
  await wait(g,{marks:[true,false,false],point:45})
  await g.tap('seam-go')
  await g.reaches('imprint')
  for(const a of [-15,0,15,30]){
    await g.tap('cast-up:0')
    await expect.poll(()=>g.peek()).toMatchObject({degrees:[a,0,0]})
  }
  await g.tap('cast-check')
  await g.tap('cast-next')
  await g.reaches('braid')
  await wait(g,{marks:[true,true,false]})
  await g.tap('seam-go')
  await g.reaches('chamber')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(4)
  await g.tap('chime')
  await g.tap('beat-key:0')
  await expect.poll(()=>g.peek()).toMatchObject({chime:{beat:1,pending:0}})
  await g.tap('beat-key:1')
  await expect.poll(()=>g.peek()).toMatchObject({chime:{beat:2,pending:0}})
  await g.tap('beat-window')
  await expect.poll(()=>g.peek()).toMatchObject({chime:{open:true,pending:0}})
  await g.tap('beat-return')
  await expect.poll(()=>g.peek()).toMatchObject({paused:false})
  await walk(g,touch)
  await g.tap('next')
  await g.reaches('braid')
  await wait(g,{marks:[true,true,true],pose:[2,0,0],point:45})
}

async function fix(g:Game,stage:number,target:number) {
  const bar=await g.spot('seam-dial')
  await g.page.touchscreen.tap(bar.x+bar.w*(180+target)/360,bar.y+bar.h/2)
  await expect.poll(async()=>Math.abs((await view(g)).mark-target)).toBeLessThanOrEqual(2)
  for(let i=0;i<2;i++){
    const v=await view(g)
    if(v.ready) break
    await g.tap(v.mark<target?'seam-plus':'seam-minus')
  }
  await wait(g,{pins:stage,ready:true})
  await g.tap('seam-pin')
  await wait(g,{pins:stage+1})
  const v=await view(g)
  for(const distance of v.gaps.slice(0,v.pins)) expect(Math.abs(distance)).toBeLessThan(1e-10)
}

test('星路 · 三颗星，三道切痕和两把钟，合在一起留下八个交点 @expedition',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await milestones(g,browserName==='chromium')
  await g.settle()
  await g.capture('assembled')
  await g.tap('seam-go')
  await wait(g,{inside:true,pins:0,framed:false,ready:false,ticks:[108,90,162]})
  await g.fits(field)
  await g.capture('before')
  await g.tap('seam-pin')
  await wait(g,{pins:0})
  await g.tap('seam-hint')
  await wait(g,{hint:true})
  await fix(g,0,55)
  await fix(g,1,65)
  await g.capture('axis')
  await fix(g,2,-101)
  await wait(g,{framed:true,pins:3,chosen:0,crossings:[3,4,1]})
  await g.fits(['seam-back','seam-guide','seam-orbit','seam-inspect','seam-undo','seam-again','seam-end'])
  await g.capture('eight')
  await g.tap('seam-inspect')
  await wait(g,{chosen:1})
  await g.tap('seam-undo')
  await wait(g,{pins:2,framed:true})
  await g.tap('seam-recall')
  await wait(g,{pins:3,crossings:[3,4,1]})
  await g.tap('seam-end')
  await wait(g,{inside:false})
  await g.tap('seam-back')
  await g.reaches('home')
  await page.reload()
  await g.ready()
  await enter(g)
  await wait(g,{marks:[true,true,true],pins:3,framed:true,crossings:[3,4,1]})
  g.clean()
})
