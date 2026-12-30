import {expect,test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'

const first='4oieVwE8RA62DAwBSEFORAYBAP8CA_w'
const bridge='4oieVwGMbW6LDAwBSEFORAYBAf8CA_w'
const tower='4oieVwFGmqkEDAwBSEFORAYBAgP-__w'
const origin=[1,2,3,4]
const goal=[-1,2,3,-4]
const tip=async(g:Game,state:Record<string,unknown>)=>{
  await expect.poll(()=>g.peek()).toMatchObject({moving:false,...state})
}
const keys=['back','hand-edit','hand-view','hand-undo','hand-hint','hand-reset',...Array.from({length:6},(_,i)=>'hand-turn:'+i)]
async function moves(g:Game,route:number[]){
  let n=(await g.peek()).steps as number
  for(const action of route){
    await g.tap('hand-turn:'+action)
    await tip(g,{steps:++n,impact:null})
  }
}

test('四维翻印 · 从玩家 Wiki 侧入 W，撤销后翻出镜面 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('wiki')
  const book=page.frameLocator('dialog.handbook iframe')
  await book.locator('#q').fill('翻印码')
  const article=book.locator('#seal')
  await expect(article.locator('.answer p')).not.toBeVisible()
  const link=article.locator('a[href^="./#w="]')
  await expect(link).toHaveAttribute('href','./#w='+first)
  if(info.project.use.hasTouch) await link.tap()
  else await link.click()
  await g.reaches('seal')
  await tip(g,{site:0,guest:true,rest:2,now:origin,hand:1,matched:0,steps:0})
  await g.fits(keys)
  await g.capture('mould')
  await moves(g,[4])
  await tip(g,{hand:0,rest:1,w:[5,-1,1],now:[-4,2,3,1]})
  await g.capture('side')
  await g.tap('hand-undo')
  await tip(g,{rest:2,hand:1,now:origin,steps:0})
  await moves(g,[4,4])
  await tip(g,{done:true,now:goal,hand:-1,matched:3,rest:0})
  await g.fits(['back','hand-edit','hand-undo','hand-next','hand-reset','hand-exit'])
  await g.capture('left')
  await g.tap('hand-next')
  await tip(g,{site:1,rest:4,hand:1,now:origin,steps:0})
  g.clean()
})

test('四维翻印 · 两枚白楔在中途拦住金珠，转过视角再查手册',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+bridge)
  await g.reaches('seal')
  await tip(g,{site:1,rest:4})
  for(const i of [0,1]){
    await g.tap('hand-turn:'+(4+i))
    await tip(g,{steps:0,rest:4,now:origin,impact:[0,i,expect.closeTo(35.876249,5)]})
    await g.capture('stop-'+i)
  }
  const initial=await g.peek()
  const b=await g.spot('hand-view')
  const a:[number,number]=[b.x+b.w*.26,b.y+b.h*.33]
  const z:[number,number]=[b.x+b.w*.65,b.y+b.h*.57]
  if(browserName==='chromium')await g.drag(a,z)
  else {
    await page.mouse.move(...a)
    await page.mouse.down()
    await page.mouse.move(...z,{steps:7})
    await page.mouse.up()
  }
  await expect.poll(async()=>(await g.peek()).camera).not.toEqual(initial.camera)
  await tip(g,{steps:0,now:origin})
  await g.tap('hand-hint')
  await tip(g,{tip:0,impact:null})
  const saved=await g.peek()
  const back=await g.spot('back')
  const spot:[number,number]=[back.x+back.w/2,back.y+back.h/2]
  if(browserName==='chromium')await g.drag(spot,spot,850)
  else{
    await page.mouse.move(...spot)
    await page.mouse.down()
    await page.waitForTimeout(850)
    await page.mouse.up()
  }
  const pageInBook=page.frameLocator('dialog.handbook iframe')
  await expect(pageInBook.locator('#seal h3')).toBeInViewport()
  await expect(pageInBook.locator('#seal a[href^="./#w="]')).toHaveCount(0)
  await expect(pageInBook.locator('#seal details[open]')).toHaveCount(0)
  await page.locator('dialog.handbook button').click()
  await expect(page.locator('dialog.handbook')).toHaveCount(0)
  expect(await g.peek()).toEqual(saved)
  await moves(g,[0,4,4,0])
  await tip(g,{done:true,hand:-1,steps:4,matched:3,now:goal})
  g.clean()
})

test('四维翻印 · 高塔九步，选印模后只寄出未解的题',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('','#w='+tower)
  await g.reaches('seal')
  await tip(g,{site:2,rest:9,target:[3,-2,-1,-4]})
  await moves(g,[0,2,0,4,0,3,3,1,5])
  await tip(g,{steps:9,done:true,matched:3,rest:0})
  await g.capture('tower')
  await g.tap('hand-edit')
  await tip(g,{edit:true,site:2})
  await g.fits(['back','hand-edit','hand-place:0','hand-place:1','hand-place:2','hand-prev','hand-next-mould','hand-try','hand-copy','hand-file','hand-share'])
  await g.tap('hand-place:1')
  await tip(g,{site:1})
  const k=(await g.peek()).mould as number
  await g.tap('hand-next-mould')
  await tip(g,{mould:(k+1)%24})
  const draft=await g.peek()
  await g.capture('editor')
  const wait=page.waitForEvent('download')
  await g.tap('hand-file')
  const item=await wait
  expect(item.suggestedFilename()).toBe('seal.infinity')
  const file=info.outputPath('puzzle.infinity')
  await item.saveAs(file)
  const data=await readFile(file)
  expect(data.byteLength).toBe(Buffer.from(first,'base64url').byteLength)
  await g.tap('hand-edit')
  await tip(g,{edit:false,site:2,steps:9,done:true})
  await g.open('','#w='+data.toString('base64url'))
  await g.reaches('seal')
  await tip(g,{site:1,guest:true,now:origin,steps:0,done:false,target:draft.target})
  await g.tap('hand-edit')
  await g.tap('hand-place:0')
  await g.tap('hand-prev')
  await tip(g,{site:0,edit:true,mould:k})
  await g.tap('hand-try')
  await tip(g,{edit:false,site:0,steps:0,now:origin,mould:k})
  g.clean()
})
