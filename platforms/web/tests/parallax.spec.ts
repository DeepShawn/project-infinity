import {expect,test} from '@playwright/test'
import {Game} from './game'

type Instrument = {
  phase:string
  site:number
  city:string
  landmark:string
  nights:[number,number]
  dial:number
  view:boolean
  stopped:boolean
  replayed:boolean
  target:string
  dates:number[]
  alt:number
  angle:number
  ready:boolean
  heights:number[]
}
const ticket = ['4oieVwF-P63YCAgBR0xBUwIBAA','4oieVwHoD6qvCAgBR0xBUwIBAQ','4oieVwFSXqM2CAgBR0xBUwIBAg']
const read = async(g:Game) => (await g.peek()).glass as unknown as Instrument|undefined
const fields = (...list:string[]) => ['back',...list.map(k=>'glass-'+k)]
async function phase(g:Game,name:string, extra:Record<string,unknown>={}) {
  await expect.poll(()=>read(g),{timeout:60_000}).toMatchObject({phase:name,...extra})
}
async function choose(g:Game,index:number,second:boolean) {
  const bar=await g.spot('glass-nights')
  const x=bar.x+bar.w*(index+.5)/12, y=bar.y+bar.h/2
  if (g.page.viewportSize()!.width===1280) await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
  await expect.poll(async()=>(await read(g))?.nights[second?1:0]).toBe(index)
}
async function dial(g:Game,d:number) {
  const bar=await g.spot('glass-dial')
  const x=bar.x+6+(bar.w-12)*(d-5)/115
  const y=bar.y+bar.h/2
  if (g.page.viewportSize()!.width===1280) await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
  await expect.poll(async()=>Math.abs(((await read(g))?.dial??-1)-d)).toBeLessThanOrEqual(1)
  const got=(await read(g))!.dial
  if(got!==d) await g.tap(got<d?'glass-plus':'glass-minus')
  await phase(g,'focus',{dial:d})
}

test('失传星仪 · 从谜题进城，拍到消失前后的霁舟 @layout @gpu',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['loom','beacon','umbra','returning','imprint','parallax','maze','enter'])
  await g.tap('parallax')
  await g.reaches('explore')
  await phase(g,'gap',{city:'奇恒',landmark:'石碑',dates:[1144,1149],stopped:true,target:'霁舟'})
  await g.fits(fields('begin','skip'))
  await g.capture('gap')
  await g.tap('glass-begin')
  await phase(g,'first',{stopped:true,landmark:'星仪',ready:true})
  await g.fits(fields('view','prev','nights','next','rewind','shoot'))
  await g.capture('instrument')
  await g.tap('glass-view')
  await phase(g,'first',{view:true})
  await g.capture('plaza')
  await g.tap('glass-view')
  await g.tap('glass-shoot')
  await phase(g,'second',{ready:false,landmark:'星仪',stopped:true})
  await g.tap('glass-shoot')
  await phase(g,'second',{ready:false})
  await choose(g,6,true)
  await phase(g,'second',{ready:true})
  await g.tap('glass-shoot')
  await phase(g,'focus',{stopped:true,ready:false,dial:60})
  expect((await read(g))!.angle).toBeCloseTo(7.221817,4)
  await g.fits(fields('view','minus','dial','plus','rewind','shoot'))
  await g.tap('glass-shoot')
  await phase(g,'focus',{ready:false})
  await g.capture('too-far')
  await dial(g,35)
  await g.tap('glass-shoot')
  await phase(g,'fixed',{stopped:true})
  await g.fits(fields('view','again','copy','library','sail'))
  await g.capture('fix')
  await g.tap('back')
  await g.reaches('atlas')
  g.clean()
})

test('失传星仪 · 北行换台，排除近乎重合的底片',async({page},info)=>{
  const g=await new Game(page,info).open('','#w='+ticket[2])
  await g.reaches('explore')
  await phase(g,'south',{stopped:true,city:'洁娅',landmark:'石碑'})
  const entry=(await read(g))!
  expect(entry.heights[0]).toBeCloseTo(-49.294,2)
  expect(entry.heights[1]).toBeGreaterThan(50)
  await g.capture('south')
  await g.tap('glass-north')
  await phase(g,'gap',{stopped:true,city:'凯娅兰',target:'烬笙'})
  await g.tap('glass-begin')
  await phase(g,'first',{stopped:true})
  await choose(g,1,false)
  await g.tap('glass-shoot')
  await phase(g,'second',{stopped:true})
  await choose(g,2,true)
  expect((await read(g))!.alt).toBeGreaterThan(8)
  await g.tap('glass-shoot')
  await phase(g,'second',{ready:false})
  await g.capture('small-shift')
  await choose(g,11,true)
  await g.tap('glass-shoot')
  await phase(g,'focus',{stopped:true})
  await dial(g,24)
  await g.tap('glass-shoot')
  await phase(g,'fixed',{dial:24})
  await g.tap('glass-again')
  await phase(g,'focus',{dial:24})
  await g.tap('glass-rewind')
  await phase(g,'second',{nights:[1,11]})
  await g.tap('glass-rewind')
  await phase(g,'first',{nights:[1,11]})
  g.clean()
})

test('失传星仪 · 从 Wiki 拍片，测距后实际飞抵并留下',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('&sw=1')
  await g.tap('wiki')
  const book=page.frameLocator('dialog.handbook iframe')
  await book.locator('#q').fill('双片码')
  const chapter=book.locator('#parallax')
  await expect(chapter.locator('h3')).toBeVisible()
  await expect(chapter.locator('.answer p').first()).not.toBeVisible()
  await chapter.locator('a[href^="./#w="]').click()
  await g.reaches('explore')
  await phase(g,'gap',{stopped:true})
  await g.tap('glass-skip')
  await phase(g,'gap',{stopped:true,site:1,city:'索娅',target:'砚洲',dates:[1171,1174],landmark:'水井'})
  await g.tap('glass-begin')
  await phase(g,'first',{stopped:true,ready:false})
  await g.tap('glass-prev')
  await phase(g,'first',{nights:[11,0]})
  await choose(g,9,false)
  await g.tap('glass-shoot')
  await phase(g,'second',{stopped:true,ready:false})
  await choose(g,8,true)
  await g.tap('glass-shoot')
  await phase(g,'focus',{stopped:true})
  expect((await read(g))!.angle).toBeCloseTo(3.893284,4)
  await dial(g,11)
  await g.tap('glass-minus')
  await phase(g,'focus',{dial:10,ready:false})
  await g.tap('glass-plus')
  await phase(g,'focus',{dial:11,ready:true})
  await g.tap('glass-shoot')
  await phase(g,'fixed',{stopped:true})
  await g.tap('glass-sail')
  await phase(g,'flight')
  await expect.poll(async()=>Number((await g.peek()).lg),{timeout:90_000}).toBeGreaterThan(12)
  await g.capture('away')
  await phase(g,'arrived',{target:'砚洲'})
  expect(await g.peek()).toMatchObject({flying:false,body:false,star:true,name:'砚洲'})
  await g.fits(fields('city0','city1','city2','explore'))
  await g.capture('arrived')
  await g.tap('glass-explore')
  await expect.poll(()=>read(g)).toBeUndefined()
  await g.spot('time')
  await g.tap('back')
  await g.reaches('home')
  g.clean()
})

test('失传星仪 · 收到两张底片，复算后才可起飞 @plates',async({page,browserName},info)=>{
  test.slow()
  let code=''
  if(browserName==='chromium'){
    await page.context().grantPermissions(['clipboard-read','clipboard-write'])
    const g=await new Game(page,info).open('','#w='+ticket[0])
    await phase(g,'gap',{stopped:true})
    await g.tap('glass-begin')
    await phase(g,'first',{stopped:true})
    await g.tap('glass-shoot')
    await phase(g,'second',{stopped:true})
    await choose(g,6,true)
    await g.tap('glass-shoot')
    await phase(g,'focus',{stopped:true})
    await dial(g,35)
    await g.tap('glass-shoot')
    await phase(g,'fixed',{stopped:true})
    await g.tap('glass-copy')
    await expect.poll(async()=>page.evaluate(()=>navigator.clipboard.readText())).toMatch(/^[\w-]{20,50}$/)
    code=await page.evaluate(()=>navigator.clipboard.readText())
    g.clean()
  }else{
    code='4oieVwGLMftyCwsBR0xBUwUBAAAGIw'
  }
  const player=await page.context().newPage()
  try{
    const recipient=await new Game(player,info).open('','#w='+code)
    await phase(recipient,'fixed',{stopped:true,replayed:true,nights:[0,6],dial:35,city:'奇恒'})
    expect((await read(recipient))!.angle).toBeCloseTo(7.221817,4)
    await recipient.spot('glass-sail')
    recipient.clean()
  }finally{
    await player.close()
  }
  const g=await new Game(page,info).open('&invalid=1','#w=4oieVwEopJ_sCwsBR0xBUwUBAAAGJA')
  await phase(g,'invalid',{replayed:false})
  await g.tap('glass-retry')
  await phase(g,'gap',{stopped:true,replayed:false})
  g.clean()
})
