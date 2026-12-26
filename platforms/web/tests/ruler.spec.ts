import { expect, test } from '@playwright/test'
import { Game } from './game'

type Reading = {
  station:number; kind:string; ratio:number; period:number; horizon:number | null
  laps:number; after:number | null; parts:number[]; path:number[]; links:number[]
  stamped:boolean; count:number; met:boolean; selected:number; help:boolean
}
type Snapshot = {
  level:string; meter:Reading | null; tick:number; paused:boolean; done:boolean; hash:string
}
const state = async (g:Game) => g.peek() as unknown as Promise<Snapshot>
const instrument = async (g:Game) => (await state(g)).meter
const ports = ['ruler-port:0','ruler-port:1','ruler-port:2','ruler-port:3']
const titles = ['ruler-back','ruler-help']
const controls = ['ruler-minus','ruler-laps','ruler-plus','ruler-free','ruler-stamp']
async function room(g:Game, n:number) {
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:'+n)
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=> (await state(g)).tick).toBeGreaterThan(4)
  await g.tap('ruler')
  await g.spot('ruler-back')
}

async function walk(g:Game, touch:boolean) {
  await expect.poll(async()=> (await state(g)).meter).toBeNull()
  if(!touch) {
    await g.page.keyboard.down('w')
    try { await expect.poll(async()=> (await state(g)).done).toBe(true) }
    finally { await g.page.keyboard.up('w') }
    return
  }
  const {width,height}=g.page.viewportSize()!
  const channel=await g.page.context().newCDPSession(g.page)
  const stick=(type:'touchStart'|'touchMove'|'touchEnd',y:number)=>channel.send('Input.dispatchTouchEvent',{
    type,touchPoints:type==='touchEnd'?[]:[{id:1,x:width*0.21,y:height*y}],
  })
  await stick('touchStart',0.78)
  try {
    await stick('touchMove',0.60)
    await expect.poll(async()=> (await state(g)).done).toBe(true)
  } finally {
    await stick('touchEnd',0)
    await channel.detach()
  }
}

test('量尺拨圈、前后测站和脚下的光心 @gpu',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await room(g,16)
  const frozen=await state(g)
  expect(frozen).toMatchObject({level:'量到无穷',paused:true,done:false,meter:{
    kind:'finite',station:0,ratio:2,period:1,parts:[4,4],horizon:12,laps:3,after:11,count:0,met:true,
  }})
  await g.fits([...titles,...controls,'ruler-next'])
  await g.settle()
  await g.capture('front')
  await g.tap('ruler-plus')
  await expect.poll(()=>instrument(g)).toMatchObject({after:11.5,laps:4})
  await g.tap('ruler-laps')
  await expect.poll(()=>instrument(g)).toMatchObject({after:11.96875,laps:8})
  await g.tap('ruler-free')
  await expect.poll(()=>instrument(g)).toMatchObject({station:-1,horizon:12})
  const {width,height}=page.viewportSize()!
  await page.touchscreen.tap(width*0.72,height*0.34)
  await expect.poll(()=>instrument(g)).toMatchObject({kind:'wall',horizon:null})
  await g.capture('off-axis')
  await g.tap('ruler-center')
  await expect.poll(()=>instrument(g)).toMatchObject({horizon:12})
  await g.tap('ruler-fixed')
  expect(await state(g)).toMatchObject({tick:frozen.tick,hash:frozen.hash})
  await g.tap('ruler-stamp')
  await expect.poll(()=>instrument(g)).toMatchObject({count:1,stamped:true})
  expect((await state(g)).tick).toBe(frozen.tick+1)
  await g.tap('ruler-next')
  await expect.poll(()=>instrument(g)).toMatchObject({station:1,kind:'infinite',ratio:0.5,horizon:null,after:116,met:true})
  await g.capture('reverse')
  await g.tap('ruler-stamp')
  await expect.poll(()=>instrument(g)).toMatchObject({count:2})
  expect((await state(g)).tick).toBe(frozen.tick+2)
  await g.tap('ruler-stamp')
  await walk(g,browserName==='chromium')
  await g.spot('next')
  await g.capture('first-done')
  g.clean()
})

test('换尺要连接两间房，旧做法不会得印，房间接力会重演印记',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await room(g,17)
  const frozen=await state(g)
  expect(frozen).toMatchObject({level:'换尺',meter:{horizon:12,count:0,met:false,links:[1,0,3,2]}})
  await g.tap('ruler-stamp')
  await expect.poll(()=>state(g)).toMatchObject({tick:frozen.tick+1,meter:{count:0,met:false}})
  await g.tap(ports[0]!)
  await g.tap(ports[3]!)
  await expect.poll(()=>instrument(g)).toMatchObject({kind:'wall',met:false,links:[3,-1,-1,0]})
  await g.capture('open')
  await g.tap(ports[2]!)
  await g.tap(ports[1]!)
  await expect.poll(()=>instrument(g)).toMatchObject({kind:'finite',ratio:4,period:2,horizon:16,links:[3,2,1,0],path:[0,2,0],met:true})
  const parts=(await instrument(g))!.parts
  expect(parts).toHaveLength(3)
  ;[4,7,2].forEach((x,i)=>expect(parts[i]).toBeCloseTo(x,9))
  await g.capture('closed')
  await g.tap('ruler-stamp')
  await expect.poll(()=>state(g)).toMatchObject({tick:frozen.tick+4,meter:{stamped:true,count:1}})
  await g.tap('ruler-back')
  await g.tap('pause')
  await g.spot('relay')
  const end=await state(g)
  await g.tap('relay')
  await g.reaches('relay')
  await g.tap('relay-end')
  await expect.poll(()=>g.peek()).toMatchObject({verified:true,tick:end.tick,hash:end.hash})
  await g.tap('back')
  await g.reaches('chamber')
  await g.tap('m0')
  await g.tap('ruler')
  await expect.poll(()=>instrument(g)).toMatchObject({horizon:16,stamped:true})
  await g.tap('ruler-stamp')
  await walk(g,browserName==='chromium')
  await g.spot('next')
  await g.capture('second-done')
  g.clean()
})

test('测量房星图、量尺、接线和帮助在小屏横竖屏可操作 @layout',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:17')
  await g.fits(['back','maze','enter',...Array.from({length:18},(_,i)=>'room:'+i)])
  await g.settle(0.85)
  await g.capture('atlas')
  await g.tap('enter')
  await g.reaches('chamber')
  await g.fits(['pause','ruler','glass'])
  await g.tap('ruler')
  await g.fits([...titles,...ports,...controls])
  await g.settle()
  await g.capture('station')
  await g.tap('ruler-help')
  await expect.poll(()=>instrument(g)).toMatchObject({help:true})
  await g.capture('guide')
  await g.tap('ruler-help-close')
  await g.tap(ports[0]!)
  await g.tap(ports[0]!)
  await expect.poll(()=>instrument(g)).toMatchObject({links:[-1,-1,3,2],kind:'wall'})
  await g.fits([...titles,...ports,'ruler-free','ruler-stamp'])
  await g.capture('cut')
  await g.tap('ruler-free')
  await g.fits([...titles,'ruler-center','ruler-fixed'])
  await g.tap('ruler-back')
  await g.fits(['pause','ruler','glass'])
  g.clean()
})

test('在分屏星图进入第十八间，翻转手机后仍能从同一测站接线', async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await page.setViewportSize({width:390,height:390})
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:17')
  await g.fits(['back','maze','enter',...Array.from({length:18},(_,i)=>'room:'+i)])
  await g.settle()
  await g.capture('square-atlas')
  await g.tap('enter')
  await g.reaches('chamber')
  await g.tap('ruler')
  await expect.poll(()=>instrument(g)).toMatchObject({station:0,horizon:12})
  const start=await state(g)
  await g.fits([...titles,...ports,...controls])
  for (const id of ports) {
    const button=await g.spot(id)
    expect(button.y+button.h).toBeLessThan(390/2-25)
  }
  const bar=await g.spot('ruler-laps')
  expect(bar.y).toBeGreaterThan(390/2+25)
  await g.tap(ports[0]!)
  await expect.poll(()=>instrument(g)).toMatchObject({selected:0})
  await g.capture('square-wiring')
  await page.setViewportSize({width:568,height:320})
  await g.settle(0.35)
  await g.fits([...titles,...ports,...controls])
  await g.tap(ports[3]!)
  await expect.poll(()=>instrument(g)).toMatchObject({kind:'wall',selected:-1})
  await g.capture('small-landscape')
  await page.setViewportSize({width:320,height:568})
  await g.settle(0.35)
  await g.tap(ports[2]!)
  await expect.poll(()=>instrument(g)).toMatchObject({selected:2})
  await g.tap(ports[1]!)
  await expect.poll(()=>instrument(g)).toMatchObject({horizon:16,period:2})
  expect((await state(g)).tick).toBe(start.tick+2)
  await g.capture('small-wired')
  g.clean()
})
