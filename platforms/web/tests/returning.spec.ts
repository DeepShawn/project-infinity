import {writeFile} from 'node:fs/promises'
import {expect,test} from '@playwright/test'
import {Game} from './game'

type Clock={
  task:number; setting:[number,number]; rank:number; angles:number[]; arrivals:number[];
  t:number; times:[number,number,number,number]; duration:number; horizon:number;
  alive:[boolean,boolean]; points:[[number,number],[number,number]]; target:number;
  gap:number; seen:number; done:boolean; seals:number; record:number[]; hint:number[];
  running:boolean; guide:boolean
}
const read=(g:Game)=>g.peek() as unknown as Promise<Clock>
const check=(g:Game,q:Partial<Clock>)=>expect.poll(()=>read(g)).toMatchObject(q)
const fields=['back','guide','dial','zero','play','next','clock','level','level:0','level:1',
  'delay','delay:0','delay:1','mark','recall','hint','path:0','path:1',
  ...Array.from({length:7},(_,i)=>'task:'+i)].map(n=>'rift-'+n)

async function enter(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['loom','beacon','umbra','returning','imprint','maze','enter','back'])
  await g.tap('returning')
  await g.reaches('returning')
}
function contact(q:Clock){
  const [[x,y],[a,b]]=q.points
  expect(q.t).toBe(q.times[1])
  expect(q.alive).toEqual([true,true])
  expect(x).toBeCloseTo(q.t-15,10)
  expect(y).toBe(0)
  expect(Math.hypot(x-a,y-b)).toBeCloseTo(1.5,10)
}
async function advance(g:Game,idx:0|1|2|3){
  const target=(await read(g)).times[idx]
  expect(target).toBeGreaterThan(0)
  await g.tap('rift-next')
  await check(g,{t:target,running:false})
  return read(g)
}

test('先到的我 · 门高、收录与同一台时 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.fits(fields)
  await check(g,{task:0,t:0,setting:[10,40],seals:0,done:false,target:-1})
  await g.capture('rift-start')
  await g.tap('rift-guide')
  await check(g,{guide:true})
  await g.fits(['rift-close'])
  await g.capture('rift-guide')
  await g.tap('rift-close')
  await g.tap('rift-hint')
  await check(g,{hint:[12,40]})
  await g.tap('rift-level:1')
  await check(g,{setting:[11,40]})
  await g.tap('rift-level:1')
  await check(g,{setting:[12,40],target:0})
  await advance(g,0)
  await advance(g,2)
  await advance(g,3)
  await g.tap('rift-mark')
  await check(g,{seen:1,done:true,record:[12,40],seals:1})
  await g.capture('rift-goal')
  await g.tap('rift-mark')
  await check(g,{task:1,seen:0,t:0,done:false})
  await g.tap('rift-back')
  await g.reaches('atlas')
  g.clean()
})

test('先到的我 · 先果、归来与一次发射的三个落点 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('rift-task:6')
  await check(g,{task:6,setting:[27,70]})
  await g.tap('rift-path:1')
  await check(g,{rank:1,t:0})
  const launch=await read(g)
  expect(launch.angles[0]).toBe(0)
  expect(launch.angles[1]).toBeCloseTo(-48.652626,5)
  expect(launch.angles[2]).toBeCloseTo(-114.406,2)
  const old=await advance(g,0)
  expect(old.points[1][0]).toBe(4)
  const impact=await advance(g,1)
  contact(impact)
  await g.capture('rift-impact')
  const early=await advance(g,3)
  expect(early.times[2]-early.t).toBeCloseTo(3.305,3)
  expect(early.alive).toEqual([true,true])
  expect(Math.hypot(...early.points[1])).toBeCloseTo(15,10)
  await g.capture('rift-early')
  await g.tap('rift-path:2')
  await check(g,{rank:2,t:early.t,alive:[false,false]})
  const alternate=await read(g)
  await page.reload()
  await g.ready()
  await enter(g)
  await check(g,alternate)
  await g.tap('rift-path:1')
  await check(g,early)
  const closed=await advance(g,2)
  expect(closed.alive).toEqual([true,false])
  expect(closed.points[0][0]).toBeCloseTo(6,10)
  expect(closed.points[0][1]+old.points[1][1]).toBeCloseTo(6.75,10)
  expect(closed.t-old.t).toBeCloseTo(17.5,10)
  await writeFile(info.outputPath('rift.json'),JSON.stringify({launch,old,impact,early,alternate,closed}))
  g.clean()
})

test('先到的我 · 三路同刻、改门位与回看',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('rift-task:5')
  await check(g,{setting:[18,49]})
  await g.tap('rift-level:1')
  await check(g,{setting:[19,49]})
  await g.tap('rift-delay:0')
  await check(g,{setting:[19,48]})
  await g.fits([...fields,'rift-path:2'])
  await g.tap('rift-path:2')
  await check(g,{rank:2})
  await advance(g,0)
  contact(await advance(g,1))
  await advance(g,2)
  await g.tap('rift-mark')
  await check(g,{seen:0,seals:0})
  const end=await advance(g,3)
  expect(end.gap).toBeCloseTo(.040101,6)
  await g.tap('rift-mark')
  await check(g,{seen:4})
  await g.tap('rift-path:1')
  await check(g,{t:end.t,rank:1})
  await g.tap('rift-mark')
  await check(g,{seen:6})
  await g.tap('rift-path:0')
  await check(g,{t:end.t,rank:0})
  await g.tap('rift-mark')
  await check(g,{seen:7,record:[19,48],done:true,seals:1})
  await g.capture('rift-chord')
  await g.tap('rift-level:1')
  await check(g,{t:0,setting:[20,48],seen:0,done:false,seals:1})
  await g.tap('rift-recall')
  await check(g,{setting:[19,48],seen:7,done:true,t:0})
  g.clean()
})

test('先到的我 · 触控双门、倒送与倒带',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  async function drag(from:[number,number],to:[number,number]){
    if(browserName==='chromium')return g.drag(from,to,170)
    await page.mouse.move(...from)
    await page.mouse.down()
    try{
      await page.mouse.move(...to,{steps:6})
      await page.waitForTimeout(165)
    }finally{await page.mouse.up()}
  }
  const p=await g.spot('rift-dial')
  const x=p.x+p.w*.5
  await drag([x,p.y+.78*p.h],[x,p.y+.13*p.h])
  await check(g,{setting:[42,40]})
  const d=await g.spot('rift-delay')
  await drag([d.x+10,d.y+d.h*.5],[d.x+d.w-1,d.y+d.h*.5])
  await check(g,{setting:[42,80]})
  await g.tap('rift-play')
  await expect.poll(async()=> (await read(g)).t).toBeGreaterThan(0)
  const s=await g.spot('rift-clock')
  const sy=s.y+s.h*.5
  await drag([s.x+2,sy],[s.x+s.w-1,sy])
  const end=await read(g)
  await check(g,{t:end.horizon,running:false})
  await drag([s.x+s.w-1,sy],[s.x+1,sy])
  await check(g,{t:0,running:false,seen:0,seals:0})
  g.clean()
})
