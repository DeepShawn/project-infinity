import {expect, test} from '@playwright/test'
import {Game} from './game'

type State = {
  loop:boolean; place:number; port:number; group:number; help:boolean; test:number
  count:number; steps:number[]; raw:number[]; angle:number; error:number; met:boolean; marks:number
  hint:boolean; next:number; routes:number; warning:boolean; kept:boolean[]
  trial:number; trialRaw:number[]; bearing:number[]
}
const view = (g:Game) => g.peek() as unknown as Promise<State>
const check = (g:Game, s:Partial<State>) => expect.poll(()=>view(g)).toMatchObject(s)
const seq = (key:string,n:number) => Array.from({length:n},(_,i)=>key+':'+i)
const dial = ['orbit-back','orbit-help',...seq('orbit-mode',2),...seq('port',24)]
const row = [...seq('sector',6),'orbit-open']
const options = [...seq('loop-stage',5),'orbit-undo','orbit-reset']
async function open(g:Game) {
  await g.fits(['armillary','harbor','letter','inbox','set'])
  await g.tap('armillary')
  await g.reaches('armillary')
  await check(g,{loop:false,place:0})
}
async function play(g:Game) {
  await g.tap('orbit-mode:1')
  await check(g,{loop:true})
}
async function sail(g:Game, steps:number[]) {
  for (const [i,port] of steps.entries()) {
    await g.tap('port:'+port)
    await check(g,{count:i+1,port})
  }
}

test('万象星盘 · 星图、分区、限步与引航 @layout @gpu', async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await open(g)
  await g.fits([...dial,...row,'station:0','station:1','station:12','station:13'])
  await g.capture('ring-atlas')
  await g.tap('port:19')
  await check(g,{place:19,group:3})
  await g.tap('sector:5')
  await check(g,{place:10,group:5})
  await g.fits([...dial,...row,'station:10','station:11','station:22','station:23'])
  await g.tap('station:23')
  await g.tap('orbit-open')
  await g.reaches('journey')
  // Opening the chart itself does not change the journey's reader version.
  await expect.poll(()=>g.peek()).toMatchObject({rings:-1})
  await g.tap('back')
  await g.reaches('armillary')
  await check(g,{loop:false,place:23})
  await play(g)
  await g.fits([...dial,...options,'orbit-hint'])
  await g.tap('orbit-help')
  await check(g,{help:true})
  await g.fits(['orbit-close'])
  await g.capture('ring-help')
  await g.tap('orbit-close')
  await check(g,{help:false})
  await g.tap('port:6')
  await check(g,{warning:true,count:0})
  await g.tap('orbit-hint')
  await check(g,{hint:true,routes:2,next:2**21+2})
  await g.capture('ring-guidance')
  await g.tap('port:2')
  await check(g,{count:1,port:2,routes:0,next:0})
  await g.tap('orbit-undo')
  await check(g,{port:0, count:0, routes:2})
  await sail(g,[1,11,0])
  await check(g,{met:true,marks:1,raw:[-23,23,20,0],error:0})
  await g.fits([...dial,...options,'orbit-next','orbit-index'])
  await g.settle()
  await g.capture('ring-triangle')
  await g.tap('orbit-next')
  await check(g,{test:1,count:0,hint:false})
  await g.tap('orbit-back')
  await g.reaches('home')
  g.clean()
})

test('万象星盘 · 同角不同向、交换两圈、漫游回北与重开 @gpu',async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await open(g)
  await play(g)
  await sail(g,[1,11,0])
  await g.tap('loop-stage:1')
  await sail(g,[2,3,12,0])
  await check(g,{met:true,marks:2})
  await g.tap('loop-stage:2')
  await sail(g,[1,2])
  await g.tap('port:1')
  await check(g,{warning:true,port:2,count:2})
  for(const i of [0,12,14,0]) await g.tap('port:'+i)
  await check(g,{met:true,marks:3,error:0,raw:[-521,521,-400,-600]})
  await g.settle()
  const a=await view(g)
  await g.fits([...dial,...options,'orbit-swap','orbit-next'])
  await g.capture('ring-forward')
  await g.tap('orbit-swap')
  await check(g,{met:false,raw:[-521,521,-600,-400],error:15.76872569,marks:3})
  const b=await view(g)
  expect(a.angle).toBe(b.angle)
  expect(a.bearing.slice(0,2)).toEqual(b.bearing.slice(0,2))
  expect(a.bearing[2]).toBeCloseTo(-b.bearing[2]!,12)
  await g.fits([...dial,...options,'orbit-swap','orbit-retry'])
  await g.capture('ring-reverse')
  await g.tap('orbit-retry')
  await check(g,{count:0,hint:true,routes:4})
  await g.tap('orbit-recall')
  await check(g,{met:true,steps:a.steps})
  await g.tap('loop-stage:3')
  await g.tap('orbit-hint')
  await check(g,{routes:32})
  const half=[1,3,5,16,23,0]
  await sail(g,half)
  await check(g,{angle:180,marks:4,met:true,kept:[true,true,true,true]})
  await g.tap('orbit-next')
  await check(g,{test:4,port:0})
  await sail(g,[...half,23,16,5,3,1,0])
  await check(g,{angle:0,error:-1,marks:4,count:12})
  await g.settle()
  await g.capture('ring-north')
  await g.tap('orbit-undo')
  await check(g,{port:1,count:11})
  await g.tap('orbit-mode:0')
  await check(g,{loop:false,place:1})
  await g.tap('orbit-back')
  await g.reaches('home')
  await page.reload()
  await g.ready()
  await open(g)
  await play(g)
  await check(g,{test:4,port:1,count:11,marks:4})
  await g.tap('loop-stage:2')
  await check(g,{met:true,steps:a.steps})
  g.clean()
})

test('万象星盘 · 试航滑过两星、抬手撤销与空间手势',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await open(g)
  const {x,y,w,h}=await g.spot('orbit-dial')
  // Playwright's WebKit driver exposes single taps and mouse drags.
  // Exercise the actual pointer path without scripting any game state.
  if (browserName === 'chromium') {
    await g.drag([x+w*.81,y+h/2],[x+w*.22,y+h/2])
  } else {
    await page.mouse.move(x+w*.81,y+h/2)
    await page.mouse.down()
    await page.mouse.move(x+w*.22,y+h/2,{steps:6})
    await page.mouse.up()
  }
  await check(g,{group:1,place:2})
  await play(g)
  await sail(g,[1,11])
  const before=await view(g)
  const finger=browserName === 'chromium' ? await page.context().newCDPSession(page) : null
  const at=async(i:number)=>{
    const s=await g.spot('port:'+i)
    return {x:s.x+s.w/2,y:s.y+s.h/2,id:1}
  }
  try {
    const start = await at(0)
    if (finger) await finger.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[start]})
    else {
      await page.mouse.move(start.x,start.y)
      await page.mouse.down()
    }
    await check(g,{trial:0,trialRaw:[-23,23,20,0],steps:[1,11],marks:0})
    await g.capture('ring-trial')
    const end = await at(1)
    if (finger) await finger.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[end]})
    else await page.mouse.move(end.x,end.y,{steps:5})
    await check(g,{trial:1,count:2,marks:0})
  } finally {
    if (finger) {
      await finger.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
      await finger.detach()
    } else await page.mouse.up()
  }
  await expect.poll(()=>view(g)).toEqual(before)
  await g.tap('port:0')
  await check(g,{met:true,marks:1})
  g.clean()
})

const screens=['dark-star','meridian','harbor','sling','ripple','undertow','imprint','chamber','letter','braid','reef','loom','umbra','bezel','axiom','sandbox','beacon','sonar','atlas','chamber','explore','postlight','studio','journey']
const exits=["dark-back","star-back","ferry-back","shot-back","wave-back","return-back","back","pause m4","back","seam-back","reef-back","loom-back","back","echo-back","proof-back","shut back","back","ear-back","back","pause m4","back","post-back","back","back"]
for(let j=0;j<4;j++) {
  test('万象星盘 · 逐站出发与返回 @expedition '+(j+1)+'/4',async({page},info)=>{
    test.slow()
    const g=await new Game(page,info).open()
    await open(g)
    for(let i=j*6;i<j*6+6;i++) {
      await g.tap('port:'+i)
      await check(g,{place:i})
      await g.tap('orbit-open')
      await g.reaches(screens[i]!)
      await expect.poll(()=>g.stats()).toMatchObject({transitioning:false})
      for(const key of exits[i]!.split(' ')) await g.tap(key)
      await g.reaches('armillary')
      await check(g,{loop:false,place:i,marks:0})
    }
    g.clean()
  })
}
