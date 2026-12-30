import {expect,test} from '@playwright/test'
import {Game} from './game'

type Library={
  phase:string, site:number, ready:boolean, turns:[number,number], max:number, chart:boolean, sent:boolean,
  landmark:string, cursor:number, won:boolean, score:number, actual:number, plain:number, goal:number,
  arrivals:number[], selected:number, replay:boolean
}

const letters=["4oieVwG20DqeDQ0BRk9MSQcBAAAGIwAA","4oieVwEwd2DIDQ0BRk9MSQcBAAAGIwYA","4oieVwEJAfeODQ0BRk9MSQcBAQkICwAA","4oieVwGPpq3YDQ0BRk9MSQcBAQkICwYA","4oieVwGhisY0DQ0BRk9MSQcBAgELGAAA","4oieVwH3ATjrDQ0BRk9MSQcBAgELGAcP"] as const
const read=async (g:Game)=>(await g.peek()).library as unknown as Library|undefined
async function stage(g:Game,phase:string,rest:Partial<Library>={}){
  await expect.poll(()=>read(g),{timeout:60_000}).toMatchObject({ready:true,phase,...rest})
  return (await read(g))!
}
const targets=(...controls:string[])=>['back','shelf-chart',...controls.map(k=>'shelf-'+k)]
async function tapFraction(g:Game,key:string,f:number,inset=0) {
  const r=await g.spot(key)
  const x=r.x+inset+(r.w-2*inset)*f, y=r.y+r.h/2
  if(g.page.viewportSize()!.width===1280) await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
}

async function turns(g:Game,k:number){
  const p=(await read(g))!
  await tapFraction(g,'shelf-line',(k-1)/(p.max-1),6)
  await expect.poll(async()=>(await read(g))?.turns[p.selected]).toBe(k)
}

test('星光藏书 · 两封信都被读懂，仍要分开保住两个年代 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+letters[4])
  await stage(g,'plan',{site:2,chart:true,turns:[1,2],plain:2049,max:24,goal:1976})
  await g.fits(targets('less','line','more','a','b','send'))
  await g.capture('both')
  await turns(g,7)
  await stage(g,'plan',{turns:[7,8]})
  await g.tap('shelf-b')
  await stage(g,'plan',{selected:1})
  await turns(g,12)
  await g.tap('shelf-send')
  const half=await stage(g,'inspect',{won:false,turns:[7,12],cursor:1140,score:2105,sent:true})
  expect(half.arrivals[0]).toBeCloseTo(11364.3045471,5)
  expect(half.arrivals[1]).toBeCloseTo(11387.91,2)
  await g.fits(targets('log','original','again','show'))
  await g.capture('gap')
  await g.tap('shelf-again')
  await stage(g,'plan',{sent:false,selected:1,turns:[7,12],score:0})
  await turns(g,15)
  await g.capture('later')
  await g.tap('shelf-send')
  const both=await stage(g,'inspect',{won:true,turns:[7,15],cursor:1136,score:4025,sent:true})
  expect(both.arrivals[1]).toBeCloseTo(11402.0808728,5)
  await g.fits(targets('log','original','again','copy'))
  await g.capture('success')
  await tapFraction(g,'shelf-log',6.5/12)
  const lost=await stage(g,'inspect',{cursor:1139,won:true})
  expect(lost.landmark).not.toBe('星仪')
  await tapFraction(g,'shelf-log',7.5/12)
  await stage(g,'inspect',{cursor:1140,landmark:'星仪',sent:true})
  await g.tap('shelf-original')
  const prior=await stage(g,'inspect',{cursor:1140,actual:2049,sent:false})
  expect(prior.landmark).not.toBe('星仪')
  await g.capture('before')
  await g.tap('shelf-original')
  await stage(g,'inspect',{cursor:1140,landmark:'星仪',actual:4025,sent:true})
  g.clean()
})

test('星光藏书 · 从 Wiki 借两张底片，读懂前一封没送成的原因',async({page},info)=>{
  const g=await new Game(page,info).open('&sw=1')
  await g.tap('wiki')
  const book=page.frameLocator('dialog.handbook iframe')
  await book.locator('#q').fill('藏书码')
  const chapter=book.locator('#library')
  await expect(chapter.locator('h3')).toBeVisible()
  await expect(chapter.locator('.answer p').first()).not.toBeVisible()
  await chapter.locator('a[href^="./#w="]').click()
  await stage(g,'plan',{site:0,cursor:1148,landmark:'石碑',ready:true,max:8,turns:[1,0]})
  await turns(g,5)
  await g.tap('shelf-send')
  await stage(g,'inspect',{sent:true,actual:33,won:false,landmark:'石碑'})
  await g.tap('shelf-again')
  await stage(g,'plan',{sent:false,turns:[5,0]})
  await g.tap('shelf-more')
  await stage(g,'plan',{turns:[6,0]})
  await g.tap('shelf-send')
  const got=await stage(g,'inspect',{sent:true,landmark:'星仪',won:true,actual:49,goal:16})
  expect(got.arrivals[0]).toBeCloseTo(11482.732442714,6)
  const year=(await g.peek()).years
  await g.tap('shelf-original')
  await stage(g,'inspect',{sent:false,landmark:'石碑',actual:33})
  expect((await g.peek()).years).toBe(year)
  await g.tap('shelf-chart')
  await stage(g,'inspect',{chart:true})
  await g.tap('back')
  await expect.poll(async()=>(await g.peek()).glass,{timeout:60000}).toMatchObject({phase:'fixed',stopped:true,replayed:true,dial:35})
  await g.tap('glass-library')
  await stage(g,'plan',{sent:false,replay:false,turns:[1,0]})
  g.clean()
})

test('星光藏书 · 索娅的水井与可复算的藏书码',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+letters[2])
  const a=await stage(g,'plan',{site:1,plain:9,landmark:'水井',max:10})
  await turns(g,6)
  await g.tap('shelf-send')
  const found=await stage(g,'inspect',{sent:true,actual:13,won:true,goal:4,landmark:'星仪'})
  expect(found.arrivals[0]).toBeCloseTo(11731.45321154,5)
  let link:string=letters[3]
  if(browserName==='chromium'){
    await page.context().grantPermissions(['clipboard-read','clipboard-write'])
    await g.tap('shelf-copy')
    await expect.poll(()=>page.evaluate(()=>navigator.clipboard.readText())).toBe(letters[3])
    link=await page.evaluate(()=>navigator.clipboard.readText())
  }
  g.clean()
  const player=await page.context().newPage()
  try{
    const friend=await new Game(player,info).open('','#w='+link)
    expect(await stage(friend,'inspect',{replay:true,sent:true,ready:true})).toEqual({...found,replay:true})
    await friend.tap('shelf-again')
    await stage(friend,'plan',{replay:false,turns:[6,0],sent:false,landmark:a.landmark})
    await friend.tap('shelf-send')
    expect(await stage(friend,'inspect',{won:true})).toEqual(found)
    friend.clean()
  }finally{
    await player.close()
  }
})

test('星光藏书 · 从双片码进城，连续重放保持同一个早晨',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w=4oieVwGLMftyCwsBR0xBUwUBAAAGIw')
  await expect.poll(async()=>(await g.peek()).glass,{timeout:60000}).toMatchObject({phase:'fixed',stopped:true})
  await g.tap('glass-library')
  await stage(g,'plan',{site:0,cursor:1148})
  await turns(g,6)
  let stamp:number|string|boolean|undefined
  for(let j=0;j<3;j++){
    await g.tap('shelf-send')
    await stage(g,'inspect',{won:true,actual:49,sent:true})
    stamp??=(await g.peek()).years
    await g.tap('shelf-original')
    await stage(g,'inspect',{won:true,actual:33,sent:false})
    expect((await g.peek()).years).toBe(stamp)
    await g.tap('shelf-again')
    await stage(g,'plan',{sent:false,turns:[6,0],actual:33})
  }
  g.clean()
})
