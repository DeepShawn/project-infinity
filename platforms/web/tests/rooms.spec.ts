import {expect, test} from '@playwright/test'
import {Game} from './game'
import {rooms} from './room-data'

const tick = async (g:Game) => Number((await g.peek()).tick)
async function openRoom(g:Game, index:number) {
  await g.reaches('atlas')
  if (index) await g.tap('room:'+index)
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(()=>tick(g)).toBeGreaterThan(4)
  await expect.poll(()=>g.peek()).toMatchObject({level:rooms[index]!.level, paused:false})
}
async function read(g:Game, index:number, keyboard=false) {
  const {id,level}=rooms[index]!
  await g.spot('room-wiki')
  const before = await g.peek()
  expect(before).toMatchObject({level, paused:true})
  if (keyboard) await g.page.keyboard.press('h')
  else await g.tap('room-wiki')
  const reader = g.page.frameLocator('dialog.handbook iframe')
  const topic = reader.locator('#'+id)
  await expect(topic.locator('h3')).toBeInViewport()
  await expect(topic.locator('h3')).toContainText(level)
  await expect(reader.locator('details[open]')).toHaveCount(0)
  await expect(topic.locator('details:not(.answer) summary')).toHaveCount(1)
  await expect(topic.locator('.answer p')).toBeHidden()
  return {reader,topic,before}
}
async function backToPause(g:Game, before:Awaited<ReturnType<Game['peek']>>) {
  await g.page.locator('dialog.handbook button').click()
  await expect(g.page.locator('dialog.handbook')).toHaveCount(0)
  await g.spot('room-wiki')
  expect(await g.peek()).toEqual(before)
}

test('本关攻略 · 暂停直达、提示与独立书签 @layout @gpu', async ({page,browserName},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await openRoom(g,0)
  await g.tap('pause')
  await g.fits(['m0','room-wiki','m1','m2','relay','m4'])
  await page.screenshot({path:info.outputPath('paused.png')})
  const {reader,topic,before}=await read(g,0)
  await topic.locator('details:not(.answer) summary').click()
  await expect(topic.locator('details:not(.answer) p')).toBeVisible()
  await expect(topic.locator('.answer p')).toBeHidden()
  await topic.locator('.pin').click()
  await expect(reader.locator('#bookmark')).toHaveAttribute('href','#room-wake')
  // On WebKit a Playwright capture injects a stylesheet into the child
  // document. Keep its CSP strict and check visible geometry on both engines.
  await expect(topic.locator('details:not(.answer) p')).toBeInViewport()
  if (browserName === 'chromium') await page.screenshot({path:info.outputPath('first-hint.png')})
  await backToPause(g,before)
  const again=await read(g,0)
  await expect(again.reader.locator('#bookmark')).toHaveAttribute('href','#room-wake')
  await again.topic.locator('.answer summary').click()
  await expect(again.topic.locator('.answer p')).toBeVisible()
  await backToPause(g,before)
  await g.tap('m0')
  await expect.poll(()=>tick(g)).toBeGreaterThan(Number(before.tick))
  g.clean()
})

test('本关攻略 · 第十关查手册后仍在过去，能留下另一条线',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await openRoom(g,9)
  await expect.poll(()=>tick(g)).toBeGreaterThan(145)
  await g.tap('glass')
  await g.spot('loom')
  const start=await tick(g)
  await g.tap('fork')
  await g.tap('loom')
  await expect.poll(()=>tick(g)).toBeLessThan(start*.7)
  await g.tap('pause')
  const {topic,before}=await read(g,9,true)
  expect(before).toMatchObject({outside:true,lives:1})
  await topic.locator('details:not(.answer) summary').click()
  await expect(topic.locator('details:not(.answer) p')).toBeVisible()
  await backToPause(g,before)
  await g.tap('m0')
  await g.tap('into')
  await expect.poll(()=>g.peek()).toMatchObject({outside:false,lives:2})
  g.clean()
})

test('本关攻略 · 在过去读手册时页面被回收，续玩回到未分叉的现在',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await openRoom(g,9)
  await expect.poll(()=>tick(g)).toBeGreaterThan(155)
  await g.tap('glass')
  await g.spot('loom')
  const departure=await tick(g)
  await g.tap('fork')
  await g.tap('loom')
  await expect.poll(()=>tick(g)).toBeLessThan(departure*.7)
  await g.tap('pause')
  const {topic,before}=await read(g,9)
  expect(before).toMatchObject({outside:true,lives:1})
  await topic.locator('details:not(.answer) summary').click()
  await expect(topic.locator('details:not(.answer) p')).toBeVisible()
  await page.reload()
  await g.ready()
  await g.tap('resume')
  await g.reaches('chamber')
  await expect.poll(()=>g.peek()).toMatchObject({level:'平行线',outside:false,lives:1})
  expect(await tick(g)).toBeGreaterThanOrEqual(departure)
  g.clean()
})

test('本关攻略 · 接手后仍能查原房间，退出回到自己的时刻',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await openRoom(g,6)
  await g.tap('pause')
  await g.spot('relay')
  const own=await g.peek()
  await g.tap('relay')
  await g.reaches('relay')
  await g.tap('take')
  await g.reaches('chamber')
  const {before}=await read(g,6)
  expect(before).toMatchObject({guest:true,tick:0})
  await backToPause(g,before)
  await g.tap('m4')
  await g.spot('relay')
  expect(await g.peek()).toEqual(own)
  g.clean()
})

test('本关攻略 · 关名和编号直达，普通查词不泄露解答',async({page})=>{
  await page.goto('./wiki.html')
  const q=page.locator('#q')
  const direct=page.locator('#direct')
  await expect(page.locator('#room-index .room-list a')).toHaveCount(rooms.length)
  for(const [i,{id,level}] of rooms.entries()){
    for(const key of [level,'第 '+(i+1)+' 关']){
      await q.fill(key)
      await expect(direct).toHaveAttribute('href','#'+id)
      await expect(page.locator('#'+id)).toBeVisible()
    }
  }
  for(const key of ['第十关','第１０间','第十间','第 10 间 平行线']){
    await q.fill(key)
    await expect(direct).toHaveAttribute('href','#room-lines')
  }
  await q.press('Enter')
  await expect(page).toHaveURL(/#room-lines$/)
  await expect(page.locator('#room-lines h3')).toBeInViewport()
  await q.fill('０４')
  await expect(direct).toHaveAttribute('href','#sling')
  await q.fill('让方块悬在踏板上方')
  await expect(direct).toBeHidden()
  await expect(page.locator('article:visible')).toHaveCount(0)
  await q.fill('双生钟楼')
  await expect(page.locator('#room-index')).toBeHidden()
  await direct.click()
  await expect(page.locator('#room-tower h3')).toBeInViewport()
  await expect(page.locator('details[open]')).toHaveCount(0)
  await page.locator('#room-tower a[href="#room-index"]').click()
  await expect(q).toHaveValue('')
  await expect(page.locator('#room-index h3')).toBeInViewport()
})

// Check the actual level name, the article anchor and a byte-for-byte observation
// of the paused chamber, across the entire atlas. Split to keep each CI job short.
for (const group of [0,5,10,15]) {
  test('本关攻略 · 逐关核对 '+(group+1)+' 到 '+(group+5),async({page},info)=>{
    test.slow()
    const g=await new Game(page,info).open()
    await g.tap('rooms')
    for(let i=group;i<group+5;i++){
      await openRoom(g,i)
      await g.tap('pause')
      const {before}=await read(g,i)
      await backToPause(g,before)
      await g.tap('m4')
      await g.reaches('atlas')
    }
    g.clean()
  })
}
