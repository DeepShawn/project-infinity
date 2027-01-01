import {expect,test} from '@playwright/test'
import {Game} from './game'
import {chase} from './inkshadow'
import {trade} from './duet'
import {begin,check,read,solve,top,article} from './letter'

const steps=['walk-n','walk-e','walk-s','walk-w','walk-cross']
const actions=['back','pause','walk-again','walk-look','walk-help',...steps]
const example=[0,4,8,9,25,26,27,23,7,11,15]
type Walk={
  cell:number[],pos:[number,number,number,number],allowed:boolean[],shafts:number[],
  landed:number,moving:number,steps:number,crossed:number,shortest:number,trace:number,hint:number,
  left:number,well:string,solved:boolean,blocked:boolean,paused:boolean,denied:boolean,hiddenW:number
}
async function stand(g:Game,shape:Partial<Walk>){
  await expect.poll(()=>g.peek(),{timeout:40_000}).toMatchObject(shape)
  return await g.peek() as unknown as Walk
}
async function visit(g:Game){
  const desk=await begin(g)
  await g.tap('wind-send')
  await solve(g)
  await g.tap('wind-add')
  await g.tap('wind-sign')
  await check(g,{ink:2052,ready:true,blue:1026})
  await g.tap('wind-send')
  const receipt=await solve(g)
  await g.fits([...top,'wind-walk','wind-post','wind-reset'])
  await g.tap('wind-walk')
  await g.reaches('inkwalk')
  await g.fits(actions)
  const start=await stand(g,{cell:[0,0,0],landed:0,trace:1,hint:-1,steps:0,shortest:10,shafts:[9,7]})
  return {start,receipt,desk}
}
test('画中迷城 · 手绘两层，走过两口井再回到信纸 @gpu @layout',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const {start,receipt,desk}=await visit(g)
  await g.capture('start')
  await g.tap('walk-cross')
  await stand(g,{steps:0,denied:true,trace:1,landed:0})
  await g.tap('walk-help')
  expect(await stand(g,{hint:0})).toEqual({...start,hint:0})
  await g.tap('walk-help')
  expect(await stand(g,{hint:-1})).toEqual(start)
  let prev=start,trace=1,crossed=0
  // Record actual rendered frames. The engine has a twelve-tick maximum
  // per frame, so even a busy software GPU must expose both crossings.
  const history=await page.evaluateHandle(()=>{
    const engine=(window as {infinity?:{game:{peek():string,screen():string}}}).infinity!.game
    const log:number[][]=[]
    function sample(){
      if(engine.screen()!=='inkwalk')return
      const s=JSON.parse(engine.peek()) as Walk
      if(s.moving===4)log.push([s.steps,s.pos[3]])
      if(!s.solved&&log.length<2000)requestAnimationFrame(sample)
    }
    sample()
    return log
  })
  for(let i=1;i<example.length;i++){
    const k=example[i]!,d=k-example[i-1]!
    const action=Math.abs(d)===16?4:[4,1,-4,-1].indexOf(d)
    expect(prev.allowed[action]).toBe(true)
    if(action===4)crossed++
    if(info.project.name==='desktop')await page.keyboard.press(['w','d','s','a','e'][action]!)
    else await g.tap(steps[action]!)
    trace=(trace|(1<<k))>>>0
    const x=k%4,z=(k>>2)%4,w=k>>4
    const now=await stand(g,{steps:i,cell:[x,z,w],trace,crossed,blocked:false,denied:false,
      solved:i===10,moving:-1,hint:-1,paused:false,left:2-crossed,well:i===4||i===8?'折返':'换层'})
    expect(now.landed).toBeGreaterThan(prev.landed)
    const [a,b,c,f]=now.pos
    expect(Math.hypot(a-2.3*(x-1.5),b,c+2.3*z,f-2.3*w)).toBeLessThan(now.solved?1:0.09)
    expect(Math.abs(now.hiddenW)).toBeCloseTo(action===4?0:1,4)
    if(i===3||i===5||i===8)await g.capture('tile-'+k)
    prev=now
  }
  const samples=await history.jsonValue()
  await history.dispose()
  for(const i of [3,7])expect(samples.some(([step,y])=>step===i&&y!>0.2&&y!<2.1)).toBe(true)
  await g.fits(['back','walk-return','walk-again'])
  await g.capture('end')
  await chase(g,info.project.name,browserName)
  expect(await stand(g,{solved:true})).toEqual(prev)
  await g.tap('walk-return')
  await g.reaches('windpost')
  expect(await read(g)).toEqual(receipt)
  await g.tap('back')
  await g.reaches('fix')
  await g.tap('back')
  await expect.poll(()=>g.peek()).toEqual(desk)
  g.clean()
})

test('画中迷城 · 随手查、停步与重走不会把脚印画回信里',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const {start,receipt}=await visit(g)
  if(browserName==='chromium'){
    const r=await g.spot('walk-look')
    await g.drag([r.x+0.2*r.w,r.y+0.3*r.h],[r.x+0.75*r.w,r.y+0.57*r.h])
    expect(await stand(g,{cell:[0,0,0]})).toEqual(start)
  }
  await g.tap('walk-help')
  await stand(g,{hint:0})
  await g.tap('walk-n')
  const first=await stand(g,{steps:1,cell:[0,1,0],moving:-1,hint:-1})
  await g.tap('pause')
  await g.fits(['back','pause','walk-go'])
  expect(await stand(g,{paused:true})).toEqual({...first,paused:true})
  await article(g,browserName,'inkwalk')
  expect(await stand(g,{paused:true})).toEqual({...first,paused:true})
  await g.tap('walk-go')
  expect(await stand(g,{paused:false})).toEqual(first)
  await g.tap('walk-n')
  await stand(g,{cell:[0,2,0],steps:2,moving:-1})
  await g.tap('walk-e')
  await stand(g,{cell:[1,2,0],steps:3,moving:-1,well:'换层',left:2})
  for(let i=1;i<=3;i++){
    const out=i%2===1
    await g.tap('walk-cross')
    await stand(g,{steps:3+i,moving:-1,crossed:i,cell:[1,2,out?1:0],left:out?1:2,well:out?'折返':'换层'})
    await g.tap('walk-help')
    await stand(g,{hint:out?1:4})
    await g.tap('walk-help')
    await stand(g,{hint:-1})
    if(i<=2)await g.capture(out?'forward':'backtrack')
  }
  await g.tap('walk-again')
  expect(await stand(g,{landed:0})).toEqual(start)
  await g.tap('back')
  await g.reaches('windpost')
  expect(await read(g)).toEqual(receipt)
  g.clean()
})

test('画中迷城 · 从玩家 Wiki 收到流星来信，十四步走回原画',async({page,context,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('&sw=1')
  await g.reaches('home')
  await expect.poll(()=>page.evaluate(()=>{
    const app=(window as {infinity?:{page:{edition():{phase:string}}}}).infinity
    return app?.page.edition().phase
  }),{timeout:75_000}).toBe('ready')
  if(browserName==='chromium'){
    await context.setOffline(true)
    expect(await page.evaluate(()=>navigator.onLine)).toBe(false)
  }
  await g.tap('wiki')
  const reader=page.frameLocator('dialog.handbook iframe')
  await reader.locator('#q').fill('流星来信')
  const entry=reader.locator('#inkwalk')
  await expect(entry).toBeVisible()
  await expect(entry.locator('details[open]')).toHaveCount(0)
  await entry.getByRole('link',{name:/打开流星来信/}).click()
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  await g.reaches('windpost')
  await check(g,{phase:'Lock',received:true,ink:1884,blue:858,shift:0})
  await g.tap('wind-left')
  await g.tap('wind-left')
  await check(g,{matches:8,shift:2})
  await g.tap('wind-invert')
  const receipt=await check(g,{phase:'Result',solved:true,hit:1884,state:'8fe7fd459d5f4dad',dye:'200f20514ac40c13'})
  await g.capture('comet')
  await g.tap('wind-walk')
  await g.reaches('inkwalk')
  let now=await stand(g,{steps:0,cell:[0,0,0],shortest:14,shafts:[9,7]})
  const path=[0,0,1,4,3,2,2,1,1,0,1,4,0,0]
  for(const [i,d] of path.entries()){
    expect(now.allowed[d]).toBe(true)
    await g.tap(steps[d]!)
    now=await stand(g,{steps:i+1,moving:-1,blocked:false,denied:false,solved:i===13})
    if(d===4)await g.capture('comet-cross-'+now.crossed)
  }
  expect(now).toMatchObject({cell:[3,3,0],crossed:2,left:0})
  await chase(g,info.project.name,browserName,true)
  expect(await stand(g,{solved:true})).toEqual(now)
  await g.tap('walk-return')
  await g.reaches('windpost')
  expect(await read(g)).toEqual(receipt)
  g.clean()
})

test('画中迷城 · 画中寄影，朋友从第四拍接手换一种解法 @gpu @layout',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await visit(g)
  for(const [i,d] of [0,0,1,4,1,1,2,4,0,0].entries()) {
    await g.tap(steps[d]!)
    await stand(g,{steps:i+1,moving:-1,blocked:false,denied:false,solved:i===9})
  }
  await trade(g,example)
  g.clean()
})
