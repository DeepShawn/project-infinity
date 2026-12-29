import {expect, test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'

const lesson = '4oieVwH2j4l1CAgBVFdJTgIBAA'
const question = '4oieVwHLhebLCgoBVFdJTgQBAAEL'
const answer = '4oieVwEU7OPIDAwBVFdJTgYBAAELDhU'
const fields = (...names:string[]) => names.map(n => 'twin-'+n)
const stars = [0,1,2,10,11,12,14,21,23].map(n => 'twin-port:'+n)
const common = [...stars,...fields('back','mail','help')]
const outgoing = [0,1,11,0], solved = [...outgoing,14,21,0]
type Link = {page:string; home:number; received:boolean; path:number[]; next:number[]; angle:number;
  blocked:number[]; guide:boolean; trial:number; clue:number; solved:boolean; moving:boolean}
const read = (g:Game) => g.peek() as unknown as Promise<Link>
const match = (g:Game,v:Partial<Link>) => expect.poll(() => read(g)).toMatchObject(v)
async function hop(g:Game, path:number[], ...stops:number[]){
  for (const port of stops) {
    await g.tap('twin-port:'+port)
    path=[...path,port]
    await match(g,{path})
  }
}
async function send(g:Game){
  await g.tap('twin-mail')
  await match(g,{page:'Mail'})
  await g.fits(fields('copy','file','link','close'))
  const saved = g.page.waitForEvent('download')
  await g.tap('twin-file')
  const file = await saved
  expect(file.suggestedFilename()).toBe('twins.infinity')
  const path = test.info().outputPath(file.suggestedFilename())
  await file.saveAs(path)
  await g.tap('twin-close')
  await match(g,{page:'Play'})
  return (await readFile(path)).toString('base64url')
}

test('双生星港 · 从 Wiki 起航，试错、找镜港与回到星盘 @layout @gpu', async ({page}, info) => {
  test.slow()
  const g = await new Game(page,info).open('&sw=1')
  await g.reaches('home')
  await g.tap('wiki')
  const reader = page.frameLocator('dialog.handbook iframe')
  await reader.locator('.lesson').click()
  await expect(reader.locator('#twins')).toBeInViewport()
  await expect(reader.locator('#twins .answer p')).not.toBeVisible()
  const link = reader.locator('#twins a[href^="./#w="]')
  await expect(link).toHaveAttribute('href','./#w='+lesson)
  await link.click()
  await g.reaches('twins')
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  await match(g,{path:[0],next:[1,2,10,11,12,14,21,23],received:false,solved:false})
  await g.fits([...common,...fields('prev','next')])
  await g.capture('ports')
  await g.tap('twin-help')
  await match(g,{page:'Help'})
  await g.capture('guide')
  await g.tap('twin-close')
  await hop(g,[0],1)
  await g.fits([...common,...fields('undo','again')])
  await hop(g,[0,1],11,0)
  await match(g,{blocked:[1,11],moving:false,next:[2,10,12,14,21,23]})
  expect((await read(g)).angle).toBeCloseTo(31.586338096527914,8)
  await g.fits([...common,...fields('undo','hint')])
  await g.tap('twin-port:1')
  await g.settle(.15)
  await match(g,{path:outgoing})
  await hop(g,outgoing,21,14,0)
  await match(g,{moving:false,solved:false,next:[]})
  expect((await read(g)).angle).toBeCloseTo(63.172676193055835,8)
  await g.fits([...common,...fields('undo','reset','again')])
  await g.capture('wrong')
  await g.tap('twin-again')
  await match(g,{path:outgoing})
  await g.tap('twin-hint')
  await match(g,{clue:14,guide:true})
  await g.capture('mirror')
  await hop(g,outgoing,14)
  await match(g,{clue:21})
  await g.fits([...common,...fields('undo','hint','again')])
  await hop(g,[...outgoing,14],21,0)
  await match(g,{path:solved,solved:true,moving:false,angle:0})
  await g.fits([...common,...fields('undo','reset','launch')])
  await g.capture('homecoming')
  await g.tap('twin-launch')
  await g.reaches('armillary')
  await expect.poll(()=>g.peek()).toMatchObject({count:0,marks:0,loop:true})
  await g.tap('orbit-back')
  await g.reaches('twins')
  await match(g,{path:solved,solved:true})
  await g.tap('twin-back')
  await g.reaches('home')
  g.clean()
})

test('双生星港 · 用两个文件往返，来信锁住去程', async ({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+lesson)
  await g.reaches('twins')
  await hop(g,[0],1,11,0)
  const sent=await send(g)
  expect(sent).toBe(question)
  await g.open('','#w='+sent)
  await g.reaches('twins')
  await match(g,{received:true,path:outgoing})
  await g.fits([...common,...fields('reset','hint')])
  await page.keyboard.press('Backspace')
  await g.settle(.2)
  await match(g,{path:outgoing})
  await hop(g,outgoing,14)
  await g.tap('twin-undo')
  await match(g,{path:outgoing})
  await hop(g,outgoing,14,21,0)
  const reply=await send(g)
  expect(reply).toBe(answer)
  // Opening another fragment keeps the same document. Make the sender
  // visibly distinct so a poll cannot accept its solved board as the reply.
  await g.tap('twin-undo')
  const pending=solved.slice(0,-1)
  await match(g,{path:pending,solved:false,received:true})
  await g.open('','#w='+reply)
  await g.reaches('twins')
  await match(g,{path:solved,solved:true,received:true})
  await expect.poll(async()=> (await g.stats()).transitioning).toBe(false)
  await g.tap('twin-reset')
  await match(g,{path:[0],received:false})
  await g.tap('twin-prev')
  await match(g,{path:[23]})
  await g.tap('twin-next')
  await match(g,{path:[0]})
  await g.tap('twin-back')
  await match(g,{path:pending,solved:false,received:true})
  g.clean()
})

test('双生星港 · 长按与滑动只试航，方向键可独立解题 @desktop',async ({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+lesson)
  await g.reaches('twins')
  const center=async(i:number)=>{
    const {x,y,w,h}=await g.spot('twin-port:'+i)
    return {x:x+w/2,y:y+h/2}
  }
  const a=await center(1), b=await center(11)
  if(browserName==='chromium' && info.project.name!=='desktop'){
    const c=await page.context().newCDPSession(page)
    await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[a]})
    await match(g,{trial:1})
    await c.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[b]})
    await match(g,{trial:11})
    await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    await c.detach()
  } else {
    await page.mouse.move(a.x,a.y)
    await page.mouse.down()
    await match(g,{trial:1})
    await page.mouse.up()
    await match(g,{trial:-1,path:[0]})
    await page.mouse.down()
    await page.mouse.move(b.x,b.y)
    await match(g,{trial:11})
    await page.mouse.up()
  }
  await match(g,{trial:-1,path:[0]})
  const key=(name:string)=>page.keyboard.press(name)
  await key('e')
  await match(g,{path:[1]})
  await key('q')
  await match(g,{path:[0]})
  for(const [n,to] of solved.entries()){
    if(!n)continue
    const available=(await read(g)).next
    expect(available).toContain(to)
    for(const i of available){
      await key('ArrowRight')
      await match(g,{trial:i})
      if(i===to)break
    }
    await key('Enter')
    await match(g,{path:solved.slice(0,n+1)})
  }
  await match(g,{solved:true,angle:0})
  g.clean()
})
