import {writeFile} from 'node:fs/promises'
import {expect,test} from '@playwright/test'
import {Game} from './game'

type Course={
  mission:number; speed:number; angle:number; frame:boolean; running:boolean; guide:boolean
  t:number; duration:number; end:string; level:number; drift:number; times:number[]; gates:boolean[]
  rotating:number[]; inertial:number[];target:number; solved:boolean; stamps:number; best:number[]; pinned:number[]; parallel:boolean
}
const read=(g:Game)=>g.peek() as unknown as Promise<Course>
const check=(g:Game,part:Partial<Course>)=>expect.poll(()=>read(g)).toMatchObject(part)
const fields=['back','help','dial','pin','recall','world','angle','angle:0','angle:1',
  'speed','speed:0','speed:1','axes','event','fly','clock','zero','play',
  ...Array.from({length:6},(_,i)=>'trip:'+i)].map(n=>'burn-'+n)
async function enter(g:Game){
  await g.tap('braid')
  await g.reaches('braid')
  await g.fits(['dark-star','seventh','narrows','seam-guide','seam-back','seam-go','phase-sea','seam-station:0'])
  await g.tap('narrows')
  await g.reaches('narrows')
}

function transform(q:Course){
  const [x,y,u,v]=q.rotating as [number,number,number,number]
  const c=Math.cos(q.t),s=Math.sin(q.t)
  const expected=[x*c-y*s,x*s+y*c,(u-y)*c-(v+x)*s,(u-y)*s+(v+x)*c]
  for(const [i,a] of expected.entries())expect(q.inertial[i]).toBeCloseTo(a,10)
  expect(x*x+y*y+1.6/Math.hypot(x+.2,y)+.4/Math.hypot(x-.8,y)-u*u-v*v).toBeCloseTo(q.level,7)
  expect(q.drift).toBeLessThan(1e-8)
}

test('引力渡口 · 内侧开口、送达与星图 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.fits(fields)
  await check(g,{mission:0,speed:66,angle:15,gates:[false,false,false],running:false,stamps:0,target:-1})
  await g.capture('narrows-locked')
  await g.tap('burn-help')
  await check(g,{guide:true})
  await g.fits(['burn-close'])
  await g.capture('narrows-guide')
  await g.tap('burn-close')
  await g.tap('burn-speed:1')
  await check(g,{speed:68,gates:[false,false,false]})
  await g.tap('burn-speed:1')
  await check(g,{speed:70,gates:[true,false,false],end:'Moon',stamps:0})
  await g.tap('burn-event')
  await expect.poll(async()=> (await read(g)).t).toBeGreaterThan(0)
  const pass=await read(g)
  transform(pass)
  expect(pass.t).toBe(pass.times[0])
  expect(pass.rotating[0]).toBeCloseTo(.4380759585384446,9)
  expect(pass.solved).toBe(false)
  await g.capture('narrows-neck')
  await g.tap('burn-fly')
  await check(g,{running:false,solved:true,stamps:1,best:[70,15]})
  const stamp=await read(g)
  expect(stamp.t).toBe(stamp.times[1])
  expect(stamp.t).toBeLessThan(stamp.duration)
  transform(stamp)
  await g.capture('narrows-post')
  await g.tap('burn-fly')
  await check(g,{mission:1,solved:false,stamps:1,t:0})
  await g.tap('burn-back')
  await g.reaches('braid')
  g.clean()
})

test('引力渡口 · 初速不变，偏转五度，两条历史带入沙盒 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('burn-trip:2')
  await check(g,{mission:2,speed:86,angle:10,end:'Moon',target:-1})
  const wrong=await read(g)
  await g.tap('burn-pin')
  await g.tap('burn-angle:0')
  await check(g,{speed:86,angle:5,end:'Sun',parallel:true,pinned:[86,10]})
  const launch=await read(g)
  expect(launch.level).toBeCloseTo(wrong.level,13)
  expect(launch.target).toBeCloseTo(2.17882,4)
  await g.capture('narrows-pair')
  for(const i of [0,1,4]){
    await g.tap('burn-event')
    await check(g,{t:launch.times[i]!,stamps:i===4?1:0,solved:i===4})
    transform(await read(g))
  }
  const closed=await read(g)
  expect(closed.rotating[0]).toBeCloseTo(.4380759585384446,9)
  expect(closed.rotating[2]).toBeLessThan(0)
  await g.capture('narrows-return')
  await g.tap('burn-axes')
  await check(g,{...closed,frame:true})
  const inertial=await read(g)
  await g.capture('narrows-inertial')
  await g.tap('burn-world')
  await g.reaches('sandbox')
  await expect.poll(()=>g.peek()).toMatchObject({bodies:3,dim:3,tick:1,lines:2,active:0,twin:1,lever:0})
  const first=await g.peek()
  await g.capture('narrows-sandbox')
  await g.tap('menu')
  await g.tap('tab:2')
  await g.tap('line:1')
  await expect.poll(()=>g.peek()).toMatchObject({active:1,bodies:3,tick:1})
  expect((await g.peek()).hash).not.toBe(first.hash)
  await g.tap('back')
  await g.reaches('narrows')
  await check(g,inertial)
  await page.reload()
  await g.ready()
  await enter(g)
  await check(g,inertial)
  const restored=await read(g)
  await g.tap('burn-zero')
  await check(g,{solved:false,t:0,stamps:1})
  await g.tap('burn-angle:1')
  await check(g,{speed:86,angle:10,parallel:false,stamps:1})
  await g.tap('burn-recall')
  await check(g,{speed:86,angle:5,parallel:true,stamps:1})
  const recalled=await read(g)
  await writeFile(info.outputPath('narrows.json'),JSON.stringify({wrong,launch,closed,inertial,restored,recalled}))
  g.clean()
})

test('引力渡口 · L2 外飞、静海与 L3 接力',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  for(const [mission,speed,angle,events] of [[1,88,10,[0,1,2]],[3,118,90,[5]],[4,120,95,[5,3]]] as const){
    await g.tap('burn-trip:'+mission)
    await check(g,{mission,t:0,solved:false})
    const start=await read(g)
    for(let s=start.speed;s<speed;s+=2)await g.tap('burn-speed:1')
    if(angle!==start.angle)await g.tap('burn-angle:1')
    await check(g,{mission,speed,angle})
    const course=await read(g)
    for (const i of events){
      await g.tap('burn-event')
      await check(g,{t:course.times[i]!})
    }
    await check(g,{solved:true,best:[speed,angle]})
    transform(await read(g))
    await g.capture('narrows-delivery-'+mission)
  }
  await check(g,{stamps:3})
  await g.tap('burn-trip:5')
  await check(g,{mission:5,target:-1,stamps:3})
  await g.capture('narrows-free')
  g.clean()
})

test('引力渡口 · 拖星图与时间轴后倒回起点',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  // The real finger path is driven by CDP. WebKit here has taps and a
  // mouse but cannot dispatch a continuous finger path via Playwright.
  async function drag(from:[number,number],to:[number,number],hold:number){
    if(browserName==='chromium')return g.drag(from,to,hold)
    await page.mouse.move(...from)
    await page.mouse.down()
    try {
      await page.mouse.move(...to,{steps:6})
      await page.waitForTimeout(hold)
    } finally {
      await page.mouse.up()
    }
  }
  const a=await g.spot('burn-dial')
  const x=a.x+a.w*.5+a.w*.12/1.48
  const y=a.y+a.h*.5+a.w*.06/1.48
  await drag([x+a.w*.25,y],[x,y-a.w*.31],150)
  await check(g,{angle:90,speed:66,t:0})
  const b=await g.spot('burn-speed')
  const cy=b.y+b.h*.5
  await drag([b.x+10,cy],[b.x+b.w-1,cy],145)
  await check(g,{speed:124,angle:90,gates:[true,true,true]})
  const c=await g.spot('burn-clock')
  const t=c.y+c.h*.5
  await drag([c.x+1,t],[c.x+c.w-1,t],165)
  const target=await read(g)
  await check(g,{t:target.duration,running:false})
  await drag([c.x+c.w-2,t],[c.x+1,t],165)
  await check(g,{t:0,running:false})
  g.clean()
})
