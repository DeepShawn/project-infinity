import {expect,test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'

const code = '4oieVwHL34FICQkBS0VFTAMBAAA'
const birth = '#w='+code
const keys = (...a:string[]) => a.map(n=>'keel-'+n)
const pad = (i:number) => 'keel-p:'+i
const field = [...Array.from({length:25},(_,i)=>pad(i)), ...keys('back','help','mail','undo','reset','replay')]
type Snapshot = {
  page:string; stage:number; path:number[]; limit:number; blocked:number; maker:boolean; editing:boolean
  home:boolean; area:number; degrees:number; target:number|null; source:boolean; solved:boolean
  hint:number; preview:number; reply:boolean; time:number; playing:boolean
  momentum:[number,number]; theta:number; radius:number; kinetic:number; arm:number
}
const read = (g:Game) => g.peek() as unknown as Promise<Snapshot>
const check = (g:Game, fields:Partial<Snapshot>) => expect.poll(()=>read(g)).toMatchObject(fields)
const moves:Record<string,number>={'右':1,'左':-1,'上':5,'下':-5}
function parse(text:string){
  let i=0
  return Array.from(text,s=>{
    const d=moves[s]
    if(!d)throw new Error('无法照着走 '+s)
    const p=i+d
    expect(p).toBeGreaterThanOrEqual(0)
    expect(p).toBeLessThan(25)
    expect(Math.abs(p%5-i%5)+Math.abs(Math.floor(p/5)-Math.floor(i/5))).toBe(1)
    return i=p
  })
}
async function draw(g:Game,path:number[],hint=false){
  for(const [i,n] of path.entries()){
    if(hint)await check(g,{hint:n})
    await g.tap(pad(n))
    await check(g,{path:path.slice(0,i+1)})
  }
  await check(g,{time:path.length,preview:-1})
}
async function centre(g:Game,n:number){
  const {x,y,w,h}=await g.spot(pad(n))
  return {x:x+w/2,y:y+h/2}
}

test('无火转身 · 从玩家 Wiki 登船，测角与倒带 @layout @gpu',async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('&sw=1')
  await g.reaches('home')
  await g.tap('wiki')
  const book = page.frameLocator('dialog.handbook iframe')
  await book.locator('#q').fill('无火转身')
  const story = book.locator('#righting')
  await expect(story.locator('.answer li').first()).not.toBeVisible()
  const link=story.locator('a[href^="./#w="]')
  await expect(link).toHaveAttribute('href','./'+birth)
  await link.click()
  await g.reaches('righting')
  await check(g,{stage:0,target:4.5,solved:false,path:[],radius:0.5})
  await g.fits([...field,...keys('next','prev','hint')])
  await g.capture('embark')
  await g.tap('keel-help')
  await check(g,{page:'Help'})
  await g.capture('help')
  await g.tap('keel-close')
  await check(g,{page:'Pilot'})
  await draw(g,[5,6,1,0])
  await check(g,{home:true,degrees:-4.5,solved:false,area:-1})
  await g.capture('reverse')
  await g.tap('keel-reset')
  await check(g,{path:[]})
  await g.tap('keel-hint')
  await check(g,{hint:1})
  await g.capture('hint')
  await draw(g,[1,6,5,0],true)
  await check(g,{degrees:4.5,home:true,solved:true,momentum:[0,0]})
  await g.fits([...field,...keys('next','prev','invite')])
  await g.capture('docked')
  await g.tap('keel-replay')
  await check(g,{page:'Replay'})
  await g.fits(keys('prev','next','play','return'))
  const {x,y,w,h}=await g.spot('keel-time')
  await page.mouse.move(x+w*0.375,y+h/2)
  await page.mouse.down()
  await check(g,{playing:false})
  await page.mouse.up()
  const frame=await read(g)
  expect(frame.time).toBeCloseTo(1.5,1)
  expect(frame.momentum[0]).toBeGreaterThan(.1)
  expect(frame.momentum[0]+frame.momentum[1]).toBeCloseTo(0,10)
  expect(frame.kinetic).toBeGreaterThan(0)
  expect(frame.radius).toBeCloseTo(Math.sqrt(7/13),8)
  await g.capture('motion')
  await g.tap('keel-prev')
  await check(g,{time:1,theta:0,momentum:[0,0]})
  await g.tap('keel-next')
  await check(g,{time:2,playing:false})
  expect((await read(g)).theta).toBeCloseTo(10.5*Math.PI/180,9)
  await g.tap('keel-return')
  await check(g,{page:'Pilot',time:4,solved:true})
  await g.tap('keel-back')
  await g.reaches('home')
  g.clean()
})

test('无火转身 · 按攻略原文逐字走完五关',async ({page},info)=>{
  test.slow()
  await page.goto('./wiki.html#righting')
  const answer=page.locator('#righting .answer')
  await answer.locator('summary').click()
  const lines=await answer.locator('li').allInnerTexts()
  expect(lines).toHaveLength(5)
  const g=await new Game(page,info).open('',birth)
  await g.reaches('righting')
  for(const [stage,line] of lines.entries()){
    const sentence = line.match(/[上下左右　]+。$/)
    if (!sentence)throw new Error('走法未找到 '+line)
    const path=parse(sentence[0].slice(0,-1).replaceAll('　',''))
    await check(g,{stage,limit:path.length,path:[]})
    await draw(g,path)
    await check(g,{home:true,solved:true,radius:.5})
    const state=await read(g)
    expect(state.degrees).toBe(state.target)
    expect(state.area).toBe([1,-2,5,-7,11][stage])
    await g.capture('loop-'+stage)
    await g.tap('keel-next')
  }
  await check(g,{stage:-1,maker:true,editing:false,path:[]})
  g.clean()
})

test('无火转身 · 从星港借偏角，返回不改动星路',async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w=4oieVwH2j4l1CAgBVFdJTgIBAA')
  await g.reaches('twins')
  const path=[0]
  for(const i of [1,11,0]){
    await g.tap('twin-port:'+i)
    path.push(i)
    await expect.poll(()=>g.peek()).toMatchObject({path,moving:false})
  }
  const {angle}=await g.peek()
  expect(angle).toBeCloseTo(31.5863380965,8)
  await g.fits(['twin-dock','twin-undo','twin-hint'])
  await g.capture('harbour')
  await g.tap('twin-dock')
  await g.reaches('righting')
  await check(g,{stage:-1,path:[],source:true,target:Number(angle),limit:12})
  await g.fits([...field,...keys('leave','again','hint')])
  await draw(g,parse('右右右右上上左左左下左下'))
  await check(g,{area:7,degrees:31.5,home:true,solved:true})
  await g.capture('compass')
  await g.tap('keel-leave')
  await g.reaches('twins')
  await expect.poll(()=>g.peek()).toMatchObject({path,angle,solved:false})
  g.clean()
})

test('无火转身 · 触控试走、连续拖动、键盘逐格撤步 @desktop',async ({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('',birth)
  await g.reaches('righting')
  const c=browserName==='chromium' && info.project.name!=='desktop'?await page.context().newCDPSession(page):undefined
  const stroke=async (type:'touchStart'|'touchMove'|'touchEnd',to:number)=>{
    const p=await centre(g,to)
    if(c){
      await c.send('Input.dispatchTouchEvent',{type,touchPoints:type==='touchEnd'?[]:[p]})
    }else{
      await page.mouse.move(p.x,p.y)
      if(type==='touchStart')await page.mouse.down()
      if(type==='touchEnd')await page.mouse.up()
    }
  }
  await stroke('touchStart',1)
  await check(g,{preview:1,radius:0.733799385705,path:[]})
  await stroke('touchEnd',1)
  await check(g,{preview:-1,radius:.5,path:[]})
  await stroke('touchStart',0)
  await g.settle(.15)
  const path:number[]=[]
  for(const n of [1,6,5,0]){
    await stroke('touchMove',n)
    path.push(n)
    await check(g,{path})
  }
  await stroke('touchEnd',0)
  await c?.detach()
  await check(g,{path,solved:true})
  await page.keyboard.press('Backspace')
  await check(g,{path:[1,6,5],solved:false})
  await page.keyboard.press('ArrowDown')
  await check(g,{path,solved:true})
  g.clean()
})

async function file(g:Game,reply:boolean){
  await g.tap('keel-invite')
  await check(g,{page:'Mail',reply})
  await g.fits(keys('file','copy','send','close',...(reply?['flip']:[])))
  if(reply){
    await g.tap('keel-flip')
    await check(g,{reply:false})
    await g.tap('keel-flip')
    await check(g,{reply:true})
  }
  const waiting=g.page.waitForEvent('download')
  await g.tap('keel-file')
  const item=await waiting
  expect(item.suggestedFilename()).toBe('keel.infinity')
  const name=test.info().outputPath(reply?'reply.infinity':'question.infinity')
  await item.saveAs(name)
  await g.tap('keel-close')
  await check(g,{page:'Pilot'})
  return readFile(name)
}

test('无火转身 · 坏点自制题，朋友寄回另一条走法',async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('',birth)
  await g.reaches('righting')
  await g.tap('keel-prev')
  await check(g,{maker:true,stage:-1,target:null})
  await g.tap('keel-edit')
  await check(g,{editing:true})
  await g.tap(pad(3))
  await check(g,{blocked:8})
  await g.tap(pad(0))
  await g.tap('keel-edit')
  await check(g,{blocked:8,editing:false,path:[]})
  const strokes=parse('右右上左左下')
  await draw(g,strokes)
  await check(g,{area:2,degrees:9,home:true})
  await g.capture('workshop')
  const invite=await file(g,false)
  await g.open('','#w='+invite.toString('base64url'))
  await check(g,{stage:-1,path:[],maker:false,limit:6,blocked:8,solved:false,target:9})
  await expect.poll(()=>g.stats()).toMatchObject({transitioning:false})
  await draw(g,[1,2])
  await g.tap(pad(3))
  await g.settle(.2)
  await check(g,{path:[1,2]})
  await g.tap('keel-reset')
  const other=parse('右上上左下下')
  await draw(g,other)
  await check(g,{solved:true})
  const reply=await file(g,true)
  expect(reply.length-invite.length).toBe(other.length)
  expect(Array.from(reply.subarray(-other.length))).toEqual(other)
  await g.tap('keel-undo')
  await check(g,{path:other.slice(0,-1),solved:false})
  await g.open('','#w='+reply.toString('base64url'))
  await check(g,{path:other,solved:true,target:9,blocked:8})
  await expect.poll(()=>g.stats()).toMatchObject({transitioning:false})
  await g.tap('keel-again')
  await check(g,{path:[],target:9,blocked:8})
  await g.tap('keel-leave')
  await check(g,{path:other.slice(0,-1),solved:false})
  await expect.poll(()=>g.stats()).toMatchObject({transitioning:false})
  await g.tap('keel-leave')
  await check(g,{path:strokes,maker:true})
  g.clean()
})
