import {expect, test} from '@playwright/test'
import {Game} from './game'
import {walk} from './walk'

type Chime = {
  visible:boolean; pending:number; started:boolean; beat:number; elapsed:number; periods:number[]
  measure:number; target:number; keys:number[]; pads:number; pressed:number; echo:boolean
  meeting:number; help:boolean; hint:boolean; open:boolean
}
type View = {
  chime:Chime; tick:number; paused:boolean; lives:number; level:string; done:boolean
  hash:string; x:number; z:number
}
const world=async(g:Game)=>g.peek() as unknown as Promise<View>
const clock=async(g:Game)=>(await world(g)).chime
const titles=['beat-exit','beat-help']
const deck=['beat-rest','beat-window','beat-hint']
const doors=Array.from({length:20},(_,i)=>'room:'+i)
const keys=(n:number)=>Array.from({length:n},(_,i)=>'beat-key:'+i)
async function enter(g:Game,tower=false) {
  await g.tap('rooms')
  await g.reaches('atlas')
  if(tower) {
    await g.fits(['back',...doors,'loom','beacon','umbra','imprint','maze','enter'])
    await g.capture('atlas')
  }
  await g.tap(tower?'room:19':'room:18')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>(await world(g)).tick).toBeGreaterThan(4)
  await g.tap('chime')
  await expect.poll(()=>clock(g)).toMatchObject({visible:true,started:false,beat:0,pending:0})
}
async function press(g:Game,key:string,beat:number){
  await g.tap('beat-'+key)
  await expect.poll(()=>clock(g)).toMatchObject({beat,pending:0})
}

test('合唱时钟 · 敲两拍，共鸣打开真门，再步行穿过 @gpu',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  const before=await world(g)
  expect(before).toMatchObject({level:'合唱时钟',paused:true,done:false,lives:1,
    chime:{periods:[3,4],target:9,measure:12,keys:[-1,-1],meeting:-1,open:false}})
  await g.fits([...titles,...keys(2),...deck,'beat-return'])
  await g.tap('beat-help')
  await expect.poll(()=>clock(g)).toMatchObject({help:true})
  await g.capture('how')
  await g.tap('beat-ready')
  await g.tap('beat-hint')
  await expect.poll(()=>clock(g)).toMatchObject({help:false,hint:true})
  expect((await world(g)).hash).toBe(before.hash)
  await press(g,'key:0',1)
  await press(g,'key:1',2)
  expect(await clock(g)).toMatchObject({keys:[0,1],meeting:9,open:false})
  await g.capture('in-phase')
  await press(g,'window',10)
  const through=await world(g)
  expect(through).toMatchObject({paused:true,tick:before.tick+180,done:false,chime:{open:true,elapsed:180}})
  await g.capture('unlatched')
  await g.tap('beat-return')
  await expect.poll(async()=>(await world(g)).paused).toBe(false)
  await walk(g,browserName==='chromium')
  expect((await world(g)).z).toBeLessThan(-5)
  await g.capture('beyond')
  g.clean()
})

test('双生钟楼 · 一人合奏打不开，倒回后让过去继续弹 @layout',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g,true)
  await g.fits([...titles,...keys(3),...deck,'beat-return'])
  expect(await clock(g)).toMatchObject({periods:[4,6,8],keys:[-1,-1,-1],pads:2,target:20})
  await g.tap('beat-hint')
  await g.capture('tower')
  const start=await world(g)
  await press(g,'key:0',1)
  await press(g,'rest',2)
  await press(g,'key:1',3)
  await press(g,'rest',4)
  await press(g,'key:2',5)
  expect(await clock(g)).toMatchObject({keys:[0,2,4],meeting:20})
  await g.fits([...titles,...keys(3),...deck,'beat-echo'])
  await press(g,'window',21)
  expect(await clock(g)).toMatchObject({echo:false,open:false,pressed:1})
  await g.capture('alone')
  await press(g,'echo',0)
  expect(await world(g)).toMatchObject({tick:start.tick+1,lives:2,paused:true,
    chime:{echo:true,keys:[0,-1,-1],open:false,elapsed:1}})
  await g.capture('reprise')
  await press(g,'window',21)
  // The old performance is audible again, but both actors are still
  // on one plate. A clock alone must never complete the puzzle.
  expect(await clock(g)).toMatchObject({keys:[0,2,4],open:false,pressed:1})
  g.clean()
})

// Keep the stick partway over. Stop by the actual player's position, not by
// wall time. This also works with a software GPU drawing very few frames.
async function sideways(g:Game, right:boolean,touch:boolean) {
  const atPlate=()=>g.page.waitForFunction(r=>{
    const api=window as unknown as {infinity:{game:{peek():string}}}
    const x=Number(JSON.parse(api.infinity.game.peek()).x)
    return r?x>2.10:x<0.40
  },right,{timeout:80_000})
  // WebKit has no CDP touch stream. Exercise the same physical path
  // using the keyboard for continuous motion and taps for the console.
  if(!touch){
    const key=right?'d':'a'
    await g.page.keyboard.down(key)
    try {await atPlate()} finally {await g.page.keyboard.up(key)}
    return
  }
  const {width,height}=g.page.viewportSize()!
  const channel=await g.page.context().newCDPSession(g.page)
  const x=width*0.21, y=height*0.74
  const push=(type:'touchStart'|'touchMove'|'touchEnd',dx=0)=>channel.send('Input.dispatchTouchEvent',{
    type,touchPoints:type==='touchEnd'?[]:[{id:1,x:x+dx,y}],
  })
  await push('touchStart')
  try {
    // At full speed a single slow refresh can carry the player right
    // across the pad. Tip the stick 16 (14 on the way back) out of 50.
    await push('touchMove',(right?16:-14)*Math.max(0.82,Math.min(width,height)/390))
    await atPlate()
  } finally{
    await push('touchEnd')
    await channel.detach()
  }
}

test('双生钟楼 · 右移守住第二块踏板，由回声开门 @expedition',async({page,browserName},info)=>{
  const touch=browserName==='chromium'
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g,true)
  await press(g,'key:0',1)
  await press(g,'rest',2)
  await press(g,'key:1',3)
  await press(g,'rest',4)
  await press(g,'key:2',5)
  await press(g,'window',21)
  expect((await clock(g)).open).toBe(false)
  await press(g,'echo',0)
  await expect.poll(()=>clock(g)).toMatchObject({visible:true,echo:true,elapsed:1})
  // The door can already be open by the time touchEnd returns. Record
  // the pressure changes in the actual pictures, starting before motion.
  const trace=await page.evaluateHandle(()=>{
    const api=(window as unknown as {infinity:{game:{peek():string};onPicture?:()=>void}}).infinity
    const samples:{elapsed:number;x:number;pressed:number;open:boolean}[]=[]
    const original=api.onPicture
    api.onPicture=()=>{
      original?.()
      const w=JSON.parse(api.game.peek()) as View
      const c=w.chime
      if(!c) return
      const prev=samples.at(-1)
      if(c.pressed!==prev?.pressed||c.open!==prev.open)
        samples.push({elapsed:c.elapsed,x:w.x,pressed:c.pressed,open:c.open})
    }
    return {stop:()=>{api.onPicture=original;return samples}}
  })
  await g.tap('beat-return')
  await sideways(g,true,touch)
  expect((await world(g)).paused).toBe(false)
  // Leave the room running. The echo vanishes just after beat 20, so its
  // pressure contact is transient. The door must stay unlatched after
  // that contact is gone, even on a slow browser between two screenshots.
  await expect.poll(()=>clock(g),{timeout:100_000}).toMatchObject({
    keys:[0,2,4],open:true,pressed:2,echo:true,
  })
  const timeline=await trace.evaluate(t=>t.stop())
  await trace.dispose()
  await info.attach('plates.json',{body:JSON.stringify(timeline),contentType:'application/json'})
  const both=timeline.findIndex(s=>s.pressed===3&&!s.open)
  expect(both,JSON.stringify(timeline)).toBeGreaterThanOrEqual(0)
  expect(timeline.findIndex(s=>s.open)).toBeGreaterThan(both)
  expect((await clock(g)).elapsed).toBeGreaterThanOrEqual(21*18)
  await g.capture('two-plates')
  await sideways(g,false,touch)
  // Record the actual line of travel if the thumb stops too late.
  await expect.poll(async()=>Math.abs(Number((await world(g)).x))).toBeLessThan(0.75)
  await walk(g,touch)
  expect(await world(g)).toMatchObject({done:true,lives:2})
  await g.capture('two-beyond')
  g.clean()
})
