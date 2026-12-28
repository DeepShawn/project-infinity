import {expect,test} from '@playwright/test'
import {Game} from './game'

type Sea = {
  room:number; phase:number; port:number; tick:number; cursor:number; playing:boolean
  probe:number; power:number|null; done:number; solved:boolean; marked:boolean
  lights:(number|null)[]; guide:boolean
}
const state=(g:Game)=>g.peek() as unknown as Promise<Sea>
const check=(g:Game,values:Partial<Sea>)=>expect.poll(()=>state(g),{timeout:65000}).toMatchObject(values)
const controls=['wave-back','wave-help','wave-map','wave-play','wave-seek','wave-less','wave-phase','wave-more','wave-tower:0','wave-prev','wave-print','wave-next']
const ports=['wave-port:0','wave-port:1','wave-port:2','wave-port:3','wave-tower:1']

async function at(g:Game,name:string,x:number,y=0.5){
  const s=await g.spot(name)
  const tx=s.x+s.w*x,ty=s.y+s.h*y
  if(test.info().project.name==='desktop') await g.page.mouse.click(tx,ty)
  else await g.page.touchscreen.tap(tx,ty)
}
async function open(g:Game){
  await g.tap('braid')
  await g.reaches('braid')
  await g.fits(['seam-go','phase-sea'])
  await g.tap('phase-sea')
  await g.reaches('ripple')
}

test('相位海 · 逐帧检查海浪，极暗点和两道波门 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await open(g)
  await check(g,{room:0,tick:192,phase:0,done:0,solved:false})
  await g.fits(controls)
  await g.tap('wave-help')
  await check(g,{guide:true})
  await g.capture('readings')
  await g.tap('wave-close')
  await g.tap('wave-print')
  await check(g,{done:0,marked:false})
  await at(g,'wave-seek',.5)
  await expect.poll(async()=>Math.abs((await state(g)).cursor-96)).toBeLessThan(2)
  const tick=(await state(g)).cursor
  await check(g,{playing:false})
  await at(g,'wave-map',.25,.5)
  await check(g,{probe:16*49+12})
  await g.capture('probe')
  await at(g,'wave-phase',12/23)
  await check(g,{cursor:tick,phase:12,lights:[0,31],solved:true})
  await g.tap('wave-tower:0')
  await check(g,{probe:16*49+37,power:0})
  await g.tap('wave-play')
  await check(g,{cursor:192,playing:false})
  await g.capture('still')
  await g.tap('wave-prev')
  await check(g,{room:2,tick:192,port:0,lights:[null,null],solved:false})
  await g.fits([...controls,...ports])
  await g.tap('wave-port:3')
  await at(g,'wave-phase',20/23)
  await check(g,{tick:192,port:3,phase:20,lights:[7,189],solved:true})
  await check(g,{cursor:192})
  await g.capture('crossed')
  await g.tap('wave-back')
  await g.reaches('braid')
  g.clean()
})

test('相位海 · 两个周期算强度，三张潮印在重开后复算',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await open(g)
  const trials=[{phase:12,lights:[0,31]},{phase:6,lights:[4,190]},{phase:20,lights:[7,189]}]
  for(const [room,setting] of trials.entries()){
    await check(g,{room,done:room,tick:192,solved:false,marked:false})
    if(room===2){
      await g.tap('wave-print')
      await check(g,{done:2,marked:false})
      for(const port of [1,2,3]){
        await g.tap('wave-port:'+port)
        await check(g,{port,tick:192,solved:false})
      }
    }
    await at(g,'wave-phase',(setting.phase-1)/23)
    await g.tap('wave-more')
    await check(g,{...setting,solved:true,done:room})
    await g.tap('wave-print')
    await check(g,{marked:true,done:room+1})
    if(room===1) await g.capture('slits')
    await g.tap('wave-less')
    await check(g,{phase:setting.phase-1,marked:false,done:room+1})
    await g.tap('wave-next')
  }
  await check(g,{room:0,done:3,marked:true})
  await g.tap('wave-back')
  await g.reaches('braid')
  await g.tap('seam-back')
  await g.reaches('home')
  await page.reload()
  await g.ready()
  await open(g)
  for(const [room,setting] of trials.entries()){
    await check(g,{...setting,room,done:3,solved:true,marked:true})
    await g.tap('wave-next')
  }
  g.clean()
})
