import {expect,test} from '@playwright/test'
import {Game} from './game'

type Ink={
  phase:string,time:number,paused:boolean,duration:number,side:number,city:string,year:number,
  homes:number,walls:number,ink:number,town:number,hit:number,north:number[],south:number[],
  aligned:number[],shift:number,matches:number,trials:number,solved:boolean,state:string
}
const read=async(g:Game)=>await g.peek() as unknown as Ink
const top=['back','wind-head']
const paper=[...top,'wind-paper','wind-sign','wind-wipe','wind-send']
const moving=[...top,'wind-pause','wind-step']
const dial=[...top,'wind-left','wind-right','wind-invert']
async function check(g:Game,shape:Partial<Ink>){
  await expect.poll(()=>read(g),{timeout:55_000}).toMatchObject(shape)
  return read(g)
}
async function begin(g:Game){
  await g.reaches('home')
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('fix')
  await g.reaches('fix')
  await expect.poll(()=>g.peek()).toMatchObject({ready:true})
  const desk=await g.peek()
  await g.tap('call-mail')
  await g.fits(['back','call-replay','call-wind','call-write'])
  await g.tap('call-wind')
  await g.reaches('windpost')
  await g.fits(paper)
  return desk
}
function requireCorrection(s:Ink) {
  const matches=Array.from({length:8},(_,i)=>i).filter(i=>s.north.every((v,j)=>v===s.south[(i+j)%8]))
  expect(matches).toHaveLength(1)
  return matches[0]!
}

test('风写回信 · 样字错门，再回门口对齐八列 @layout @gpu',async({page},info)=>{
  const g=await new Game(page,info).open()
  const desk=await begin(g)
  const start=await check(g,{phase:'Draw',city:'奇恒',ink:1026,walls:272,town:0,trials:0})
  await g.capture('ink')
  await g.tap('wind-send')
  const gate=await check(g,{phase:'Lock',time:120,shift:0,trials:0})
  await g.fits(dial)
  expect(gate.town).toBeGreaterThan(0)
  expect(gate.north).toEqual([136,108,106,112,114,111,98,123])
  expect(requireCorrection(gate)).toBe(7)
  await g.capture('wind')
  await g.tap('wind-invert')
  await check(g,{phase:'Result',time:0,hit:75,ink:1026,trials:1,solved:false})
  await g.fits([...top,'wind-retry','wind-reset'])
  await g.capture('wrong')
  await g.tap('wind-retry')
  expect(await check(g,{phase:'Lock',trials:1})).toEqual({...gate,trials:1})
  if(info.project.name==='desktop')await page.keyboard.press('ArrowRight')
  else await g.tap('wind-right')
  await check(g,{matches:8,aligned:gate.north,state:gate.state,shift:7})
  await g.capture('pair')
  await g.tap('wind-invert')
  await check(g,{phase:'Result',time:0,hit:1026,town:0,trials:2,solved:true})
  await g.capture('homecoming')
  await g.tap('wind-reset')
  expect(await check(g,{phase:'Draw'})).toEqual(start)
  await g.tap('back')
  await g.reaches('fix')
  await g.tap('back')
  await expect.poll(()=>g.peek()).toEqual(desk)
  g.clean()
})

test('风写回信 · 清空后写一笔，暂停逐拍看，随手查不动原信',async({page,browserName},info)=>{
  const g=await new Game(page,info).open()
  await begin(g)
  await g.tap('wind-wipe')
  await g.tap('wind-send')
  await check(g,{phase:'Draw',ink:0})
  await g.tap('wind-head')
  await check(g,{side:1,city:'希比港'})
  const r=await g.spot('wind-paper')
  const centre:[number,number]=[r.x+r.w/2,r.y+r.h/2]
  if(browserName==='chromium'){
    await g.drag([r.x+0.12*r.w,r.y+0.18*r.h],[r.x+0.82*r.w,r.y+0.73*r.h])
    const one=await read(g)
    expect(one.ink).toBeGreaterThan(235)
    await g.spread(centre,r.h*0.07,r.h*0.46)
    await expect.poll(async()=>(await read(g)).ink).toBeGreaterThan(one.ink)
  }else{
    await page.touchscreen.tap(...centre)
    await check(g,{ink:27})
  }
  const fresh=await read(g)
  expect(fresh.ink).toBeGreaterThan(0)
  expect(fresh.ink).toBeLessThan(1026)
  await g.capture('stroke')
  await g.tap('wind-send')
  await g.tap('wind-pause')
  const pause=await check(g,{phase:'Outward',paused:true})
  await g.fits(moving)
  await g.tap('wind-step')
  const tick=await check(g,{time:pause.time+1,paused:true})
  await g.settle(0.25)
  expect(await read(g)).toEqual(tick)
  const back=await g.spot('back')
  const at={id:1,x:back.x+back.w/2,y:back.y+back.h/2}
  if(browserName==='chromium'){
    const c=await page.context().newCDPSession(page)
    try{
      await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[at]})
      await page.waitForTimeout(850)
      await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    }finally{await c.detach()}
  }else{
    await page.mouse.move(at.x,at.y)
    await page.mouse.down()
    await page.waitForTimeout(850)
    await page.mouse.up()
  }
  const handbook=page.locator('dialog.handbook')
  await expect(handbook).toBeVisible()
  await expect(page.frameLocator('dialog.handbook iframe').locator('#windpost .path')).toBeInViewport()
  await handbook.locator('button').click()
  await expect(handbook).not.toBeVisible()
  expect(await read(g)).toEqual(tick)
  await g.tap('wind-pause')
  const data=await check(g,{phase:'Lock',time:120})
  expect(data.north.reduce((a,b)=>a+b,0)).toBeGreaterThan(0)
  await g.tap('wind-left')
  await g.tap('wind-left')
  await check(g,{shift:2,matches:8})
  await g.tap('wind-invert')
  await check(g,{phase:'Result',solved:true,hit:fresh.ink,ink:fresh.ink})
  await g.tap('wind-reset')
  expect(await check(g,{phase:'Draw'})).toEqual(fresh)
  await g.tap('wind-sign')
  await check(g,{ink:1026,city:'希比港'})
  g.clean()
})
