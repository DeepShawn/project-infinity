import {expect,test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'

const first='4oieVwEsxK1fCgoBQ0FMTAQBAAAB'
type Reading={
  site:number,ready:boolean,guest:boolean,panel:string,cities:string[],four:number[],fraction:number,
  time:number,errors:number[],angle:number,aligned:boolean,marked:number,post:number,
  predictions:[number,number],actual:number,land:number,tip:number,note:string,draft:number[],
}
const read=async(g:Game)=>await g.peek() as unknown as Reading
const head=['back','call-mail','call-plane']
const trace=[...head,'call-curve','call-hint','call-minus','call-plus','call-mark']
const listen=[...head,'call-hint','call-pick:0','call-pick:1',...Array.from({length:5},(_,i)=>'call-post:'+i)]
const arrived=[...head,'call-write','call-next','call-land']
async function check(g:Game,fields:Partial<Reading>){
  await expect.poll(()=>read(g),{timeout:60_000}).toMatchObject({ready:true,...fields})
  return read(g)
}
async function tap(g:Game,key:string,f:number,inset=0){
  const b=await g.spot(key)
  const x=b.x+inset+(b.w-2*inset)*f, y=b.y+0.52*b.h
  if(test.info().project.name==='desktop')await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
}
async function tune(g:Game,position:number){
  const u=(await g.spot('call-minus')).w/48
  await tap(g,'call-curve',position,10*u)
  await check(g,{aligned:true})
}
async function record(g:Game,position:number,mask:number){
  await tune(g,position)
  await g.tap('call-mark')
  const r=await check(g,{marked:mask})
  expect(Math.max(...r.errors.map(Math.abs))).toBeLessThan(1e-7)
  return r
}
async function reset(g:Game,site:number){
  await g.tap('call-mail')
  await check(g,{panel:'Mail'})
  await g.tap('call-site:'+site)
  await check(g,{site,panel:'Desk'})
}

test('一信两城 · 四座钟有两解，听站三依然无法区分 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['back','fix','room:0','room:3','room:4','parallax','maze','enter'])
  await g.capture('atlas')
  await g.tap('fix')
  await g.reaches('fix')
  const start=await check(g,{site:0,guest:false,cities:['奇恒','希比港'],marked:0,land:-1})
  await g.fits(trace)
  await g.capture('trace')
  await g.tap('call-mark')
  await expect.poll(async()=>(await read(g)).note).toContain('过零')
  await tap(g,'call-plane',.83)
  await expect.poll(async()=>(await read(g)).angle).toBeGreaterThan(0.4)
  expect((await read(g)).four).toEqual(start.four)
  const a=await record(g,.235,1)
  expect(a.time).toBeCloseTo(4.15376,4)
  await g.capture('early')
  await g.tap('call-mark')
  await expect.poll(async()=>(await read(g)).note).toContain('记过')
  const b=await record(g,.587,3)
  expect(b.time).toBeCloseTo(10.367,3)
  expect(b.predictions).toEqual([817,817])
  await g.fits(listen)
  await g.capture('blind')
  await g.tap('call-pick:1')
  await expect.poll(async()=>(await read(g)).note).toContain('换一座')
  await g.tap('call-post:0')
  await check(g,{post:0,predictions:[761,893],actual:893,land:-1})
  await g.capture('listen')
  await g.tap('call-pick:0')
  await expect.poll(async()=>(await read(g)).note).toContain('不同')
  await g.tap('call-pick:1')
  await check(g,{land:1})
  await g.fits(arrived)
  await g.capture('located')
  g.clean()
})

test('一信两城 · 玩家 Wiki 送来的原信，定位后走进希比港',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('wiki')
  const book=page.frameLocator('dialog.handbook iframe')
  await book.locator('#q').fill('求救码')
  const article=book.locator('#fix')
  await expect(article.locator('.answer p')).not.toBeVisible()
  const link=article.locator('a[href^="./#w="]')
  await expect(link).toHaveAttribute('href','./#w='+first)
  await link.click()
  await g.reaches('fix')
  await check(g,{marked:0,guest:true})
  await record(g,.587,2)
  await record(g,.235,3)
  await g.tap('call-post:4')
  await check(g,{actual:894,predictions:[942,894]})
  await g.tap('call-pick:1')
  await check(g,{land:1})
  await g.tap('call-land')
  await g.reaches('explore')
  // The almanac can arrive while the player is still descending.
  await expect.poll(()=>g.peek(),{timeout:70_000}).toMatchObject({
    feet:true,solid:true,landing:false,folk:{year:11470,signs:0,local:{here:true,i:16,homes:130,walkers:70}},
  })
  await g.settle(.55)
  expect((await g.stats()).transitioning).toBe(false)
  const state=await g.peek()
  expect(Math.floor(Number(state.years))).toBe(11470)
  await g.capture('square')
  const {width,height}=page.viewportSize()!
  await page.touchscreen.tap(width*.5,height*.49)
  await expect.poll(()=>g.peek()).toMatchObject({folk:{local:{subject:'building',i:16}}})
  await g.capture('monument')
  await g.tap('back')
  await expect.poll(()=>g.peek()).toMatchObject({folk:{local:{subject:null,i:16}}})
  await g.tap('back')
  await g.reaches('fix')
  await check(g,{marked:3,land:1,post:4})
  g.clean()
})

test('一信两城 · 换信保留刻度，新行星各有自己的时标 @desktop',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+first)
  await g.reaches('fix')
  await check(g,{site:0})
  await g.tap('call-hint')
  await check(g,{tip:1})
  await g.tap('call-plus')
  await check(g,{fraction:.005})
  await reset(g,1)
  const a=await record(g,.681,2)
  expect(a.time).toBeCloseTo(8.8289,3)
  await reset(g,0)
  await check(g,{fraction:.005,tip:1,marked:0})
  await reset(g,1)
  await check(g,{time:a.time,marked:2})
  await record(g,.441,3)
  await g.tap('call-post:0')
  await check(g,{predictions:[595,671],actual:595})
  await g.tap('call-pick:0')
  await check(g,{land:0})
  await g.tap('call-next')
  await check(g,{site:2,cities:['凯娅兰','赫娅']})
  await record(g,.143,1)
  await record(g,.534,3)
  await g.tap('call-post:0')
  await check(g,{predictions:[553,647],actual:647})
  await g.tap('call-pick:1')
  await check(g,{land:1})
  await g.tap('call-next')
  await check(g,{site:0,marked:0})
  g.clean()
})

test('一信两城 · 出题文件只含配方，换发信人后四钟仍相同',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+first)
  const base=await check(g,{site:0})
  await record(g,.235,1)
  await g.tap('call-mail')
  await g.tap('call-write')
  await check(g,{draft:[1,0],panel:'Compose'})
  await g.tap('call-array:0')
  await check(g,{draft:[0,0]})
  await g.fits(['back','call-from:0','call-from:1',...Array.from({length:6},(_,i)=>'call-array:'+i),'call-copy','call-share','call-file','call-test'])
  await g.capture('compose')
  const wait=page.waitForEvent('download')
  await g.tap('call-file')
  const item=await wait
  expect(item.suggestedFilename()).toBe('call.infinity')
  const path=info.outputPath('case.infinity')
  await item.saveAs(path)
  const code=(await readFile(path)).toString('base64url')
  expect(code).toBe('4oieVwG69KooCgoBQ0FMTAQBAAAA')
  await g.open('','#w='+code)
  const user=await check(g,{site:0,guest:true,marked:0,land:-1})
  user.four.forEach((v,i)=>expect(v).toBeCloseTo(base.four[i]!,9))
  await record(g,.235,1)
  await record(g,.587,3)
  await g.tap('call-post:0')
  await check(g,{predictions:[761,893],actual:761})
  await g.tap('call-pick:0')
  await check(g,{land:0})
  g.clean()
})

// Tap and drag take different paths through the Rust input queue. Exercise
// the latter too, then ask the reader for the current chapter in mid-solve.
test('一信两城 · 转动截面、拖到交点，长按翻书后保留读数',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+first)
  await g.reaches('fix')
  const visit=await check(g,{site:0,guest:true,marked:0})
  async function drag(key:string,from:number,to:number,pad=0){
    const r=await g.spot(key)
    const at=(v:number):[number,number]=>[r.x+pad+(r.w-pad*2)*v,r.y+.54*r.h]
    if(browserName==='chromium')await g.drag(at(from),at(to),380)
    else {
      await page.mouse.move(...at(from))
      await page.mouse.down()
      await page.mouse.move(...at(to),{steps:9})
      await page.waitForTimeout(380)
      await page.mouse.up()
    }
  }
  await drag('call-plane',.9,.13)
  await expect.poll(async()=>(await read(g)).angle).toBeLessThan(-.55)
  const moved=await read(g)
  expect(moved.four).toEqual(visit.four)
  expect(moved.fraction).toBe(visit.fraction)
  await drag('call-curve',.05,.587,(await g.spot('call-minus')).w*10/48)
  await check(g,{aligned:true})
  await g.tap('call-mark')
  const marked=await check(g,{marked:2})
  expect(marked.time).toBeCloseTo(10.367,3)
  await drag('call-curve',.59,.23,(await g.spot('call-minus')).w*10/48)
  // Let the first mark's timed message expire before starting the hold.
  // The world is still running until the player releases the long press.
  const found=await check(g,{aligned:true,marked:2,note:''})
  expect(found.fraction).toBeCloseTo(.23,2)
  const r=await g.spot('back')
  const centre:[number,number]=[r.x+r.w/2,r.y+r.h/2]
  if(browserName==='chromium')await g.drag(centre,centre,850)
  else{
    await page.mouse.move(...centre)
    await page.mouse.down()
    await page.waitForTimeout(850)
    await page.mouse.up()
  }
  const pageInBook=page.frameLocator('dialog.handbook iframe')
  await expect(pageInBook.locator('#fix h3')).toBeInViewport()
  await expect(pageInBook.locator('#fix a[href^="./#w="]')).toHaveCount(0)
  await expect(pageInBook.locator('#fix details[open]')).toHaveCount(0)
  const frozen=await g.frames()
  await page.waitForTimeout(360)
  expect(await g.frames()).toBe(frozen)
  expect(await read(g)).toEqual(found)
  await page.locator('dialog.handbook button').click()
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  expect(await read(g)).toEqual(found)
  await g.tap('call-mark')
  await check(g,{marked:3,predictions:[817,817]})
  await g.tap('call-mail')
  await g.tap('call-replay')
  const replay=await check(g,{panel:'Desk',marked:0,tip:0,land:-1})
  expect(replay.four).toEqual(visit.four)
  g.clean()
})
