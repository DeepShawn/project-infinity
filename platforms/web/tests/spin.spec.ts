import {expect,test} from '@playwright/test'
import {Game} from './game'

type State = {
  light:boolean; test:number; arm:number[]; reference:number[]; count:number; port:number
  steps:number[]; spin:number[]; raw:number[]; power:[number,number]; phase:number
  trial:number; trialPower:[number,number]; met:boolean; marks:number; kept:boolean[]
  help:boolean; hint:boolean; routes:number; warning:boolean
}
const view=(g:Game)=>g.peek() as unknown as Promise<State>
const check=(g:Game,s:Partial<State>)=>expect.poll(()=>view(g)).toMatchObject(s)
const series=(key:string,n:number)=>Array.from({length:n},(_,i)=>key+':'+i)
const common=['orbit-back','orbit-help',...series('orbit-mode',3),...series('port',24),
  ...series('beam-stage',5),'orbit-undo','orbit-reset']
const dark=[1,15,6,7,21,0], twin=[1,15,6,8,10,0], other=[1,2,4,16,21,0]
const opposite=[-18,36,0,36], ref=[18,-36,0,-36]
async function start(g:Game) {
  await g.tap('armillary')
  await g.reaches('armillary')
  await g.tap('orbit-mode:2')
  await check(g,{light:true})
}
async function sail(g:Game,steps:number[],from=0) {
  for (const [i,port] of steps.entries()) {
    await g.tap('port:'+port)
    await check(g,{count:from+i+1,port})
  }
}

test('再转一圈 · 转满一圈后金灯熄灭 @layout @gpu',async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await start(g)
  await check(g,{test:0,steps:[],arm:[],spin:[2,0,0,0],power:[1,0],marks:0})
  await g.fits([...common,'orbit-hint'])
  await g.tap('orbit-help')
  await check(g,{help:true})
  await g.capture('spin-help')
  await g.tap('orbit-close')
  await g.tap('orbit-hint')
  await check(g,{routes:8,hint:true})
  await g.capture('spin-needle')
  await sail(g,dark)
  await check(g,{power:[0,1],spin:[-54,0,0,0],marks:1,met:true})
  await g.fits([...common,'orbit-next'])
  await g.settle()
  await g.capture('spin-eclipse')
  await g.tap('orbit-next')
  await check(g,{test:1,port:0,met:false,hint:false})
  await g.tap('orbit-hint')
  await check(g,{routes:16})
  await sail(g,[1,22,8,19,14,0])
  await check(g,{power:[.5,.5],marks:2,met:true})
  await g.settle()
  await g.capture('spin-half')
  await g.tap('beam-stage:4')
  await g.fits([...common,'phase-light','beam-keep','beam-swap','beam-clear'])
  await g.tap('beam-keep')
  await check(g,{warning:true,arm:[]})
  await g.tap('phase-light')
  await check(g,{phase:1})
  expect((await view(g)).power[0]).toBeCloseTo(.5,10)
  g.clean()
})

test('再转一圈 · 同向异号的双生航线、两条大圆与相移 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await start(g)
  await g.tap('beam-stage:2')
  await g.tap('orbit-hint')
  await check(g,{arm:other,reference:ref,routes:6})
  await sail(g,other)
  await check(g,{spin:ref,power:[1,0],met:false})
  const a=await view(g)
  await g.settle()
  await g.capture('spin-equal')
  await g.tap('orbit-retry')
  await sail(g,twin)
  await check(g,{spin:opposite,power:[0,1],raw:a.raw,met:true})
  await g.settle()
  await g.capture('spin-twin')
  await g.tap('orbit-next')
  await g.tap('orbit-hint')
  await check(g,{routes:48,test:3})
  await sail(g,dark)
  await check(g,{met:false,power:[0,1],routes:6})
  await sail(g,dark,6)
  await check(g,{met:false,power:[1,0],marks:1})
  await g.tap('orbit-retry')
  await sail(g,[...dark,2,4,6,8,10,0])
  await check(g,{met:true,spin:[1458,0,0,0],power:[1,0],marks:2})
  await g.settle()
  await g.capture('spin-double')
  await g.tap('orbit-next')
  await sail(g,other)
  await g.tap('beam-keep')
  await check(g,{test:4,count:0,arm:other,reference:ref})
  await sail(g,twin)
  await check(g,{spin:opposite,power:[0,1],phase:0})
  for(const [i,gold] of [.5,1,.5,0].entries()) {
    await g.tap('phase-light')
    await check(g,{phase:(i+1)%4})
    const {power:[x,y]}=await view(g)
    expect(x).toBeCloseTo(gold,10)
    expect(x+y).toBe(1)
    if (i===1) await g.capture('spin-bright')
  }
  await g.tap('orbit-back')
  await g.reaches('home')
  await page.reload()
  await g.ready()
  await start(g)
  await check(g,{test:4,steps:twin,arm:other,power:[0,1],kept:[false,false,true,true]})
  await g.tap('beam-swap')
  await check(g,{test:4,steps:other,arm:twin,power:[0,1],spin:ref,reference:opposite})
  await g.tap('beam-swap')
  await check(g,{steps:twin,arm:other,power:[0,1]})
  await g.tap('orbit-undo')
  await g.tap('beam-swap')
  await check(g,{warning:true,count:5,arm:other})
  await g.tap('port:0')
  await check(g,{steps:twin,power:[0,1]})
  await g.tap('beam-clear')
  await check(g,{arm:[],steps:twin})
  expect((await view(g)).power[0]).toBeCloseTo(1/3,10)
  await g.tap('beam-stage:2')
  await g.tap('orbit-undo')
  await check(g,{met:false,count:5})
  await g.tap('orbit-recall')
  await check(g,{met:true,steps:twin,marks:2})
  g.clean()
})

test('再转一圈 · 试航只预览光强，松手不写入记录',async({page,browserName},info)=>{
  const g=await new Game(page,info).open()
  await start(g)
  await sail(g,dark.slice(0,5))
  const before=await view(g)
  const s=await g.spot('port:0')
  const point={x:s.x+s.w/2,y:s.y+s.h/2,id:1}
  const finger=browserName==='chromium' ? await page.context().newCDPSession(page) : null
  try {
    if (finger) await finger.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[point]})
    else {
      await page.mouse.move(point.x,point.y)
      await page.mouse.down()
    }
    await check(g,{trial:0,trialPower:[0,1],count:5,power:before.power,met:false,marks:0})
    await g.capture('spin-trial')
  } finally {
    if (finger) {
      await finger.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
      await finger.detach()
    } else await page.mouse.up()
  }
  await expect.poll(()=>view(g)).toEqual(before)
  await g.tap('orbit-mode:1')
  await expect.poll(()=>g.peek()).toMatchObject({loop:true,count:0})
  await g.tap('orbit-mode:2')
  await expect.poll(()=>view(g)).toEqual(before)
  g.clean()
})
