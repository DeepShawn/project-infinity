import { expect, test } from '@playwright/test'
import { Game } from './game'

type Branch = {
  flutter?: boolean; practice: boolean; power: number; best: number|null; fourth:boolean
  trio:number[]; playing:boolean; tick:number; hash:string; lines:number; source:string
  sample:number; count:number; first:number; apart:number; elapsed:number; stop:string
}

const read = async (g:Game) => await g.peek() as unknown as Branch

async function ready(g:Game, detail: Partial<Branch>){
  await expect.poll(()=>read(g),{timeout:50000}).toMatchObject({flutter:true,stop:'complete',count:361,...detail})
  await g.spot('flutter-add')
  return read(g)
}

test('引力蝴蝶 · 从开端做对照，回放再进入两条历史 @gpu @layout', async ({page},info)=>{
  const g = await new Game(page,info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.fits(['butterfly','axiom','scene:10'])
  await g.tap('butterfly')
  const start=await ready(g,{practice:true,power:300,best:300,trio:[3,1,2],first:209,sample:209})
  expect(start.apart).toBeGreaterThanOrEqual(1)
  expect(start.elapsed).toBeCloseTo(209*0.28/30,10)
  await g.fits(['flutter-back','flutter-switch','flutter-w','flutter-time','flutter-star:0','flutter-star:1',
    'flutter-star:2','flutter-step:0','flutter-step:1','flutter-power','flutter-play','flutter-first',
    'flutter-zero','flutter-add'])
  await g.capture('first')
  await g.tap('flutter-time')
  await expect.poll(async()=>Math.abs((await read(g)).sample-180)).toBeLessThanOrEqual(2)
  await g.tap('flutter-play')
  await expect.poll(async()=>(await read(g)).sample).toBeGreaterThan(185)
  if((await read(g)).playing) await g.tap('flutter-play')
  await g.tap('flutter-first')
  await expect.poll(()=>read(g)).toMatchObject({sample:209,playing:false})
  await g.tap('flutter-w')
  await expect.poll(()=>read(g)).toMatchObject({fourth:true,apart:start.apart})
  await g.capture('project')
  await g.tap('flutter-w')
  await g.tap('flutter-add')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',tick:210,end:361,lines:3,active:2,twin:1,lever:0,pick:3})
  await g.settle(0.9)
  const altered=await g.peek()
  await g.capture('pair')
  await g.tap('menu')
  await g.tap('tab:2')
  await g.fits(['flutter','export','import','line:0','line:1','lose:1','line:2'])
  await g.tap('line:1')
  await expect.poll(()=>g.peek()).toMatchObject({tick:210,active:1,twin:2,lever:0})
  expect((await g.peek()).hash).not.toBe(altered.hash)
  await g.tap('back')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'feast',lines:1})
  g.clean()
})

test('引力蝴蝶 · 只在确认后保存，读档还在两个未来之间',async ({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('table')
  await g.tap('scene:2')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',lines:1})
  await g.tap('menu')
  await g.tap('tab:2')
  await g.fits(['flutter','line:0','export','import'])
  await g.tap('flutter')
  const origin=await ready(g,{practice:false,power:300,lines:1})
  expect(origin.hash).toBe(origin.source)
  await g.tap('flutter-zero')
  const control=await ready(g,{power:0,first:-1,sample:360,apart:0,source:origin.source,tick:origin.tick})
  expect(control.hash).toBe(origin.hash)
  await g.capture('control')
  await g.tap('flutter-step:1')
  const plus=await ready(g,{power:1,source:origin.source})
  expect(plus.apart).toBeGreaterThan(0)
  await g.tap('flutter-star:0')
  const other=await ready(g,{source:origin.source,tick:origin.tick,lines:1,trio:[1,3,2]})
  expect(other.hash).toBe(origin.hash)
  await g.tap('flutter-back')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',lines:1})
  await g.tap('flutter')
  const decision=await ready(g,{practice:false,lines:1})
  await g.tap('flutter-add')
  const child=decision.tick+1+decision.sample
  await expect.poll(()=>g.peek()).toMatchObject({lines:3,tick:child,active:2,twin:1,lever:0,end:decision.tick+361})
  const hash=(await g.peek()).hash
  await g.tap('back')
  await g.reaches('home')
  await g.tap('table')
  await g.reaches('sandbox')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',hash,lines:3,tick:child,active:2,twin:1,lever:0})
  g.clean()
})

test('引力蝴蝶 · 只差一格，向外与向内有不同门槛 @desktop',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('table')
  await g.tap('butterfly')
  await ready(g,{power:300})
  const bar=await g.spot('flutter-power')
  // The thumb has an extended horizontal hit box. Use the centres of the
  // visible ends, then walk the last few detents with real buttons.
  const move=async(power:number)=>{
    const x=bar.x+bar.w/2+(bar.w/2-6)*Math.cbrt(power/1000)
    if(info.project.name==='desktop') await page.mouse.click(x,bar.y+bar.h/2)
    else await page.touchscreen.tap(x,bar.y+bar.h/2)
    await expect.poll(async()=>Math.abs((await read(g)).power-power)).toBeLessThan(16)
    for(let i=0;i<16;i++){
      const n=(await read(g)).power
      if(n===power) break
      await g.tap(n>power?'flutter-step:0':'flutter-step:1')
      await expect.poll(async()=>(await read(g)).power).not.toBe(n)
    }
    await ready(g,{power})
  }
  await move(263)
  expect((await read(g)).first).toBe(-1)
  await g.tap('flutter-step:1')
  await ready(g,{power:264,best:264,first:214})
  await g.capture('detent')
  await move(-294)
  expect((await read(g)).first).toBe(-1)
  await g.tap('flutter-step:0')
  await ready(g,{power:-295,first:213,best:264})
  g.clean()
})
