import {expect,test} from '@playwright/test'
import {Game} from './game'

type Day = {open:boolean,lens:boolean,eye:number[],second:number,area:number,run:boolean,take:boolean,can:boolean,note:string,radius:number}
type State = {ready:boolean,prints:number[],dayBook:boolean,solid:boolean,day:Day,time:number,selected:number,light:number[]}
const read=async (g:Game)=>await g.peek() as unknown as State
const check=(g:Game)=>expect.poll(()=>read(g),{timeout:120_000})
async function desk(g:Game) {
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('umbra')
  await g.reaches('umbra')
  await check(g).toMatchObject({ready:true,dayBook:false,damaged:false})
  await g.fits(['back','guide','day-book','east','mid','west','street','sky-time'])
}

async function book(g:Game) {
  await g.tap('day-book')
  await check(g).toMatchObject({dayBook:true})
  await g.fits(['day-back','sun-west','sun-mid','sun-east'])
}

async function street(g:Game, side:string) {
  await g.tap('sun-'+side)
  await g.reaches('explore')
  await check(g).toMatchObject({feet:true,solid:true,day:{open:true,lens:true,can:true}})
  await g.fits(['sun-view','sun-time','sun-less','sun-more','sun-walk','sun-take','sun-run'])
  await g.settle()
}

async function seek(g:Game,second:number){
  const b=await g.spot('sun-time')
  const x=b.x+b.w*second/720,y=b.y+b.h/2
  if(test.info().project.name==='desktop') await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
  await expect.poll(async()=>Math.abs((await read(g)).day.second-second),{timeout:20000}).toBeLessThanOrEqual(2)
  for(let i=0;i<2;i++){
    const t=(await read(g)).day.second
    if(t===second)break
    await g.tap(t<second?'sun-more':'sun-less')
    await expect.poll(async()=>(await read(g)).day.second).not.toBe(t)
  }
  await check(g).toMatchObject({day:{second,run:false}})
  await g.settle(.35)
}

// These are actual pixels well inside the star rather than HUD circles.
// The apparent limb comes from the live 3D land pass, not a UI primitive.
async function fraction(g:Game,name:string){
  const {day}=await read(g)
  // The one-second button updates the clock before WebKit presents the new sky.
  // Keep the clock still and give the compositor new submissions before the single read.
  const start=(await g.stats()).submitted
  await expect.poll(async()=>(await g.stats()).submitted,{timeout:45_000}).toBeGreaterThanOrEqual(start+3)
  const current=(await read(g)).day
  expect(current.run).toBe(false)
  expect(current.second).toBe(day.second)
  let sample=0
  await g.capture(name,async image=>{
    sample=await g.page.evaluate(async({data,radius})=>{
      const png=await createImageBitmap(new Blob([Uint8Array.from(atob(data),s=>s.charCodeAt(0))]))
      const w=png.width,h=png.height
      const canvas=new OffscreenCanvas(w,h).getContext('2d')!
      canvas.drawImage(png,0,0)
      const px=canvas.getImageData(0,0,w,h).data
      png.close()
      let on=0,n=0
      const r=radius*w/innerWidth*.82
      for(let y=0;y<h;y++) for(let x=0;x<w;x++) {
        if((y+.5-h/2)**2+(x+.5-w/2)**2>r*r)continue
        n++
        if(px[4*(y*w+x)]!>140)on++
      }
      return on/n
    },{data:image.toString('base64'),radius:day.radius})
  })
  expect((await read(g)).day.second).toBe(day.second)
  console.log('Sun exposure',name,day.second,start,(await g.stats()).submitted)
  console.log('Dayfall',name,day.area,sample)
  return sample
}

test('月影入城 · 从失传的星仪走到街上，拍半食再对时 @layout @gpu',async({page},info)=>{
  test.setTimeout(360_000)
  const g=await new Game(page,info).open()
  await desk(g)
  await check(g).toMatchObject({prints:[-1,-1,-1],time:383})
  expect((await read(g)).light[2]).toBe(-1)
  await book(g)
  await g.capture('invitation')
  await street(g,'west')
  await check(g).toMatchObject({name:'苏玛',day:{second:383,area:1,take:false}})
  expect(await fraction(g,'eclipsed')).toBeLessThan(.15)
  await g.tap('sun-take')
  await check(g).toMatchObject({day:{note:'太暗，再露出一点'}})
  await seek(g,469)
  expect(await fraction(g,'full-sun')).toBeGreaterThan(.83)
  await g.tap('sun-view')
  await check(g).toMatchObject({day:{open:true,lens:false,area:0}})
  await g.capture('lit-town')
  await seek(g,427)
  await check(g).toMatchObject({day:{area:1}})
  await g.capture('dark-town')
  await g.tap('sun-view')
  await seek(g,446)
  await check(g).toMatchObject({day:{take:false}})
  await g.tap('sun-less')
  await check(g).toMatchObject({day:{second:445,take:true}})
  const a=await fraction(g,'half')
  // The interior cannot be brightened by glare spilling over the lunar limb.
  expect(Math.abs(a-(1-(await read(g)).day.area))).toBeLessThan(.04)
  await g.tap('sun-take')
  await g.reaches('umbra')
  await check(g).toMatchObject({dayBook:true,prints:[-1,-1,445],time:445})
  await g.fits(['sun-west','sun-mid','sun-east','day-west','day-back'])
  await g.capture('first-half')
  await g.tap('day-west')
  await check(g).toMatchObject({dayBook:false,time:445,selected:2,mask:0})
  expect((await read(g)).light[2]).toBe(-1)
  await g.tap('back')
  await g.reaches('atlas')
  await g.tap('umbra')
  await g.reaches('umbra')
  await check(g).toMatchObject({prints:[-1,-1,445],ready:true,damaged:false})
})

test('月影入城 · 三座街道各拍一次，换站位后按秒比较 @desktop',async({page},info)=>{
  test.setTimeout(500_000)
  const g=await new Game(page,info).open()
  await desk(g)
  await book(g)
  const shots=[409,605,445]
  for(const [i,city] of ['east','mid','west'].entries()){
    await street(g,city)
    if(!i){
      await g.tap('sun-run')
      await expect.poll(async()=>(await read(g)).day.second).toBeGreaterThan(385)
      await g.tap('sun-walk')
      await g.fits(['sun-open','photo','menu','back'])
      await g.tap('sun-open')
      await check(g).toMatchObject({day:{open:true,run:false}})
    }
    await seek(g,shots[i])
    await check(g).toMatchObject({day:{second:shots[i],take:true}})
    await g.tap('sun-take')
    await g.reaches('umbra')
    await check(g).toMatchObject({prints:shots.map((s,j)=>j<=i?s:-1),dayBook:true})
  }
  await g.fits(['sun-west','sun-mid','sun-east','day-back','day-west','day-mid','day-east'])
  await g.capture('three-moments')
  await g.tap('day-east')
  await check(g).toMatchObject({time:409,selected:0,dayBook:false})
  expect((await read(g)).light[0]).toBeCloseTo(.5,1)
})
