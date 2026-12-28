import {expect,test} from '@playwright/test'
import {Game} from './game'

type Panel = {stage:number;turn:boolean;mask:number;count:number;groups:number;points:number;clear:number;twins:number;pair:number;sites:number[][];time:number[][];playing:number;unique:boolean;marked:boolean;book:number;angle:number;help:boolean}
const panel=(g:Game)=>g.peek() as unknown as Promise<Panel>
const assertPanel=(g:Game,s:Partial<Panel>)=>expect.poll(()=>panel(g)).toMatchObject(s)
const controls=['ear-back','ear-help','ear-stage:0','ear-stage:1','ear-stage:2','ear-field',
  'ear-sound:0','ear-sound:1','ear-reset','ear-change','ear-save']
const sockets=Array.from({length:8},(_,k)=>'ear-pick:'+k)
async function enter(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:17')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(4)
  await g.tap('ruler')
  await g.tap('ruler-knock')
  await g.fits(['knock-back','knock-guide','sonar','knock-at','knock-minus','knock-plus','knock-speed','knock-fire'])
  const parent=await g.peek()
  await g.tap('sonar')
  await g.reaches('sonar')
  return {hash:parent.hash,tick:parent.tick,paused:true}
}
async function choose(g:Game,...ks:number[]){
  for(const i of ks) await g.tap('ear-pick:'+i)
}

test('听见第四维 · 同一对听筒，转门前后从三十六组到八十一组 @layout @gpu',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const original=await enter(g)
  await assertPanel(g,{stage:0,groups:1,points:25,book:0})
  await g.fits([...controls,...sockets.slice(0,4)])
  await g.tap('ear-stage:2')
  await assertPanel(g,{stage:2,turn:false,points:81})
  await g.fits([...controls,...sockets])
  await choose(g,6,7)
  await assertPanel(g,{groups:36,twins:45,unique:false,mask:192})
  const pair=await panel(g)
  expect(pair.sites[0]!.slice(0,3)).toEqual(pair.sites[1]!.slice(0,3))
  expect(pair.sites.map(s=>s[3]).sort()).toEqual([-1,1])
  expect(pair.time[0]).toEqual(pair.time[1])
  await g.tap('ear-sound:1')
  await assertPanel(g,{playing:1})
  await g.capture('twins')
  await g.tap('ear-field')
  await assertPanel(g,{pair:1})
  if(browserName==='chromium' && info.project.name!=='desktop'){
    const r=await g.spot('ear-field')
    await g.drag([r.x+r.w*.4,r.y+r.h*.4],[r.x+r.w*.7,r.y+r.h*.4],160)
    await expect.poll(async()=>Math.abs((await panel(g)).angle-pair.angle)).toBeGreaterThan(.15)
  }
  await g.tap('ear-save')
  await assertPanel(g,{book:0,help:true})
  await g.capture('listening')
  await g.tap('ear-back')
  const atGate=await panel(g)
  await g.tap('ear-change')
  await assertPanel(g,{turn:true,mask:192,groups:81,clear:81,twins:0,unique:true,marked:false,book:0})
  await g.tap('ear-sound:0')
  await assertPanel(g,{playing:0})
  const through=await panel(g)
  expect(through.sites).toEqual(atGate.sites)
  expect(through.time[0]).not.toEqual(through.time[1])
  await g.capture('through')
  await g.tap('ear-save')
  await assertPanel(g,{marked:true,book:1})
  await g.tap('ear-back')
  await g.reaches('chamber')
  await expect.poll(()=>g.peek()).toMatchObject(original)
  await g.spot('knock-fire')
  await info.attach('signatures.json',{body:JSON.stringify({pair,through}),contentType:'application/json'})
  g.clean()
})

test('听见第四维 · 选满后不能再放，三阵和出口朝向在重开后复算 @expedition',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await choose(g,0,1,2)
  await assertPanel(g,{count:2,mask:3,unique:false})
  await g.capture('diameter')
  await choose(g,1,2)
  await assertPanel(g,{mask:5,unique:true,clear:25})
  await g.tap('ear-save')
  await assertPanel(g,{marked:true,book:1})
  await g.tap('ear-save')
  await assertPanel(g,{stage:1,count:0})
  await choose(g,0,2,4)
  await assertPanel(g,{groups:54,twins:27,mask:21})
  const mirror=await panel(g)
  expect(mirror.sites[0]!.slice(0,3)).toEqual(mirror.sites[1]!.slice(0,3))
  expect(mirror.sites[0]![3]!).toBe(-mirror.sites[1]![3]!)
  await g.capture('reflection')
  await choose(g,6)
  await assertPanel(g,{groups:81,clear:81,mask:85})
  await g.tap('ear-save')
  await assertPanel(g,{marked:true,book:2})
  await g.tap('ear-save')
  await assertPanel(g,{stage:2,turn:false})
  await choose(g,6,7)
  await g.tap('ear-change')
  await g.tap('ear-save')
  await assertPanel(g,{marked:true,book:3})
  const last=await panel(g)
  await page.goto('about:blank')
  await g.open()
  await enter(g)
  await assertPanel(g,{stage:0,marked:true,mask:5,book:3})
  await g.tap('ear-stage:2')
  await assertPanel(g,{stage:2,marked:true,mask:192,turn:true,unique:true,time:last.time})
  await g.tap('ear-reset')
  await assertPanel(g,{stage:2,marked:false,mask:0,turn:false,unique:false,book:3})
  g.clean()
})

// Solve directly from Euclidean range in metres. This intentionally does not
// ask the game to enumerate positions or read an answer from the game state.
function coordinates(stage:number,signature:number[]){
  // Use an integer zero on the flat axes. In JS, negating 0 produces
  // negative zero, distinct in a strict comparison with a JSON integer.
  const r=stage===0?2:1, q=stage===0?0:1, low=stage===0?0:-1
  const choices:number[][]=[]
  for(let x=-r;x<=r;x++)for(let y=-r;y<=r;y++)for(let z=low;z<=q;z++)for(let w=low;w<=q;w++){
    const site=[x,y,z,w]
    if(site.slice(0,q===0?2:4).every((_,j)=>{
      const time=Math.hypot(...site.map((c,i)=>c-(i===j?4:0)))/343
      return Math.round(time*4000)===signature[2*j]
    }))choices.push(site)
  }
  expect(choices).toHaveLength(1)
  return choices[0]!
}
const gameTrial=(g:Game)=>g.peek() as unknown as Promise<Panel&{hunt:null|{round:number;attempts:number;filter:number;verdict:number;lit:number}}>
const verdict=(g:Game,readout:Record<string,number>)=>expect.poll(async()=>(await gameTrial(g)).hunt).toMatchObject(readout)
async function align(g:Game,goal:number[],k:number){
  const prev=(await gameTrial(g)).sites[0]!
  for(let i=0;i<4;i++){
    const n=(k+goal[i]!-prev[i]!)%k
    for(let t=0;t<n;t++)await g.tap('ear-axis:'+i)
  }
  await assertPanel(g,{sites:[goal]})
}

test('盲听寻址 · 从四只听筒的读数找出四维坐标，再接下一声 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const original=await enter(g)
  await g.tap('ear-stage:1')
  await choose(g,0,2,4,6)
  await assertPanel(g,{stage:1,mask:85,unique:true,book:0})
  await g.fits([...controls,...sockets,'ear-hunt'])
  await g.tap('ear-hunt')
  await verdict(g,{round:1,attempts:0,verdict:-1,filter:-1,lit:81})
  const ui=['ear-back','ear-help','ear-field','ear-sound:0','ear-sound:1','ear-leave','ear-check',
    ...[0,2,4,6].map(i=>'ear-light:'+i),...[0,1,2,3].map(i=>'ear-axis:'+i)]
  await g.fits(ui)
  const initial=await gameTrial(g)
  expect(initial.playing).toBe(0)
  expect(initial.sites).toEqual([[0,0,0,0]])
  const signal=initial.time[0]!
  expect(signal.filter(x=>x!==0)).toHaveLength(4)
  const answer=coordinates(1,signal)
  await g.tap('ear-light:6')
  await verdict(g,{filter:6})
  const lit=(await gameTrial(g)).hunt!.lit
  expect(lit).toBeGreaterThan(0)
  expect(lit).toBeLessThan(81)
  await g.capture('listen-w')
  if(answer.every(x=>x===0))await g.tap('ear-axis:3')
  await g.tap('ear-check')
  await verdict(g,{attempts:1,verdict:0})
  await g.tap('ear-check')
  await verdict(g,{attempts:1,verdict:0})
  await g.tap('ear-help')
  await assertPanel(g,{help:true})
  await g.tap('ear-back')
  await g.tap('ear-light:6')
  await verdict(g,{filter:-1,lit:81})
  await align(g,answer,3)
  await g.tap('ear-sound:1')
  await assertPanel(g,{playing:1,time:[signal,signal]})
  await g.tap('ear-check')
  await verdict(g,{round:1,attempts:2,verdict:1})
  await g.capture('first-found')
  await g.tap('ear-check')
  await verdict(g,{round:2,attempts:0,verdict:-1,filter:-1})
  const next=await gameTrial(g)
  expect(next.time[0]).not.toEqual(signal)
  expect(next.time[1]).toEqual(signal)
  await g.tap('ear-leave')
  await assertPanel(g,{stage:1,mask:85,unique:true,marked:false,book:0})
  expect((await gameTrial(g)).hunt).toBeNull()
  await g.tap('ear-back')
  await g.reaches('chamber')
  await expect.poll(()=>g.peek()).toMatchObject(original)
  await info.attach('located.json',{body:JSON.stringify({initial,answer,lit,next}),contentType:'application/json'})
  g.clean()
})


test('盲听寻址 · 两行同时刻的刻度可以重听，并能在平面图直接选点',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await choose(g,0,2)
  await assertPanel(g,{mask:5,stage:0,unique:true})
  await g.tap('ear-hunt')
  await verdict(g,{round:1,attempts:0})
  await g.fits(['ear-back','ear-help','ear-field','ear-rail:0','ear-rail:1',
    'ear-sound:0','ear-sound:1','ear-leave','ear-check','ear-light:0','ear-light:2','ear-axis:0','ear-axis:1'])
  const source=(await gameTrial(g)).time[0]!
  const answer=coordinates(0,source)
  const grid=await g.spot('ear-field')
  const r=await g.spot('ear-rail:1')
  const unit=r.h/40
  const spacing=Math.min(grid.h-75*unit,grid.w)*.168
  await page.touchscreen.tap(grid.x+grid.w*.5+spacing,grid.y+grid.h*.5-5*unit-2*spacing)
  await assertPanel(g,{sites:[[1,2,0,0]]})
  if(browserName==='chromium'){
    const axis=await gameTrial(g)
    // A quick swipe ending over the central point rotates the field.
    // Releasing the finger must never select that point as a guess.
    const mid=grid.y+grid.h*.5-5*unit
    await g.drag([grid.x+grid.w*.25,mid],[grid.x+grid.w*.5,mid],90)
    await expect.poll(async()=>Math.abs((await gameTrial(g)).angle-axis.angle)).toBeGreaterThan(.2)
    await assertPanel(g,{sites:[[1,2,0,0]]})
  }
  await g.tap('ear-rail:0')
  await assertPanel(g,{playing:0})
  await g.capture('plane-compare')
  await align(g,answer,5)
  await g.tap('ear-rail:1')
  await assertPanel(g,{playing:1,time:[source,source]})
  await g.tap('ear-check')
  await verdict(g,{verdict:1,attempts:1})
  await g.capture('plane-found')
  await g.tap('ear-back')
  await assertPanel(g,{book:0,marked:false,mask:5})
  g.clean()
})
