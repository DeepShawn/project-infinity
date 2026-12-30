import {expect,test} from '@playwright/test'
import {Game} from './game'

const third='4oieVwHAch9uCgoBQ0FMTAQBAgIB'
const expectAt=async (g:Game,state:Record<string,unknown>,timeout=70_000)=>{
  await expect.poll(()=>g.peek(),{timeout}).toMatchObject(state)
}

async function solve(g:Game,site:0|2) {
  await g.reaches('fix')
  await expectAt(g,{site,ready:true,marked:0,guest:site>0,land:-1})
  const ps=site===0?[.235,.587]:[.143,.534]
  for (const [i,f] of ps.entries()) {
    const rect=await g.spot('call-curve')
    const pad=(await g.spot('call-minus')).w*10/48
    const x=rect.x+pad+f*(rect.w-2*pad),y=rect.y+rect.h*.5
    if(test.info().project.name==='desktop')await g.page.mouse.click(x,y)
    else await g.page.touchscreen.tap(x,y)
    await expectAt(g,{aligned:true})
    await g.tap('call-mark')
    await expectAt(g,{marked:i===0?1:3})
  }
  await g.tap('call-post:0')
  await expectAt(g,{post:0})
  await g.tap('call-pick:1')
  await expectAt(g,{land:1,delivered:false})
  await g.fits(['back','call-bridge','call-land','call-write','call-next'])
  await g.tap('call-bridge')
  await g.reaches('chamber')
  await expectAt(g,{level:'折返增重',held:false,done:false,freight:{mass:12,scale:1,street:0,cargo:0,weighed:false}})
}

async function hold(g:Game,button:string,action:()=>Promise<void>){
  const b=await g.spot(button)
  const x=b.x+.5*b.w, y=b.y+.5*b.h
  const page=g.page
  if(test.info().project.name==='desktop'||test.info().project.name.includes('iphone')){
    await page.mouse.move(x,y)
    await page.mouse.down()
    try {await action()} finally {await page.mouse.up()}
  }else{
    const session=await page.context().newCDPSession(page)
    try {
      await session.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:1}]})
      try {await action()} finally {
        await session.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
      }
    } finally {await session.detach()}
  }
}
async function stop(g:Game,lap:number) {
  const size=1.25**lap, mass=12*size**3
  await hold(g,'seal-walk',async()=>{
    await expectAt(g,{held:true,freight:{street:1,cargo:1,brake:true,scale:size,overPan:true,weighed:false}})
    await g.settle(.35)
    await expectAt(g,{done:false,freight:{brake:true,overPan:true}})
    const s=await g.peek() as unknown as {freight:{mass:number}}
    expect(s.freight.mass).toBeCloseTo(mass,7)
    await g.capture('scale-'+lap)
  })
  await expectAt(g,{held:true,freight:{brake:false,overPan:true}})
}
async function deliver(g:Game){
  await g.tap('drop')
  await expectAt(g,{held:false,done:false,freight:{weighed:true}})
  await g.capture('receipt')
  await hold(g,'seal-walk',async()=>expectAt(g,{done:true,freight:{street:1,weighed:true}}))
  await g.spot('next')
  await g.capture('signed')
  await g.tap('next')
  await g.reaches('fix')
  await expectAt(g,{ready:true,land:1,marked:3,post:0,delivered:true})
}

test('折返增重 · 从收信台送一枚方印到希比港 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('fix')
  await solve(g,0)
  await g.fits(['pause','ruler','seal-walk','seal-pick'])
  await expectAt(g,{freight:{from:'奇恒',to:'希比港',km:6169,limit:18,homes:[19,130]}})
  await g.settle(4.8)
  await g.capture('street')
  await g.tap('seal-pick')
  await expectAt(g,{held:true})
  await g.fits(['pause','ruler','seal-walk','drop','throw'])
  await stop(g,1)
  await deliver(g)
  await g.fits(['call-land','call-bridge','call-seal','call-write','call-next'])
  await g.tap('call-seal')
  await g.reaches('seal')
  await expectAt(g,{site:0,steps:0,rest:2,guest:false})
  await g.tap('back')
  await g.reaches('fix')
  await expectAt(g,{land:1,delivered:true})
  await g.tap('call-bridge')
  await g.reaches('chamber')
  await expectAt(g,{held:false,freight:{mass:12,weighed:false}})
  await g.tap('pause')
  await g.tap('m4')
  await g.reaches('fix')
  await expectAt(g,{land:1,delivered:true})
  g.clean()
})

test('折返增重 · 在赫娅先试轻印，查手册再绕回第三次',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+third)
  await solve(g,2)
  await expectAt(g,{freight:{to:'赫娅',limit:67,km:4419}})
  await g.tap('seal-pick')
  await stop(g,1)
  await g.tap('drop')
  await g.settle(1.2)
  await expectAt(g,{held:false,done:false,freight:{weighed:false,mass:23.4375}})
  await g.tap('seal-pick')
  await expectAt(g,{held:true})
  await stop(g,2)
  await hold(g,'pause',()=>page.waitForTimeout(850))
  const book=page.frameLocator('dialog.handbook iframe')
  await expect(book.locator('#foldway h3')).toBeInViewport()
  await expect(book.locator('#foldway details[open]')).toHaveCount(0)
  const before=await g.peek()
  await page.waitForTimeout(300)
  expect(await g.peek()).toEqual(before)
  await page.locator('dialog.handbook button').click()
  await expectAt(g,{held:true,freight:{street:1,scale:1.5625,weighed:false}})
  await stop(g,3)
  await deliver(g)
  await expectAt(g,{guest:true,site:2})
  await g.tap('call-seal')
  await g.reaches('seal')
  await expectAt(g,{site:2,guest:true,steps:0,rest:9})
  g.clean()
})
