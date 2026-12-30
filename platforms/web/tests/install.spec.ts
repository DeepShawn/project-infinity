import { expect, test, type Page } from '@playwright/test'
import { Game } from './game'
import { editions } from './editions'
import type { Edition } from '../src/install'

type Browser = Window & {infinity?: {
  build:string; frames:number; page:{edition():Edition}; store:{settled():Promise<boolean>};
}}
const state = (p:Page)=>p.evaluate(()=>(window as Browser).infinity?.page.edition())
const see = (p:Page)=>expect.poll(()=>state(p),{timeout:75_000})
const frames = (p:Page)=>p.waitForFunction(()=>((window as Browser).infinity?.frames??0)>3,undefined,{timeout:75_000})
async function open(g:Game, server:Awaited<ReturnType<typeof editions>>){
  await g.page.goto(server.home+'?sw=1&tier=0&gpu=webgl')
  await frames(g.page)
  await g.reaches('home')
  await see(g.page).toMatchObject({total:server.total,ready:server.total,phase:'ready',build:server.build,candidate:''})
}
async function settings(g:Game){
  await g.tap('set')
  await g.reaches('settings')
  await g.fits(['lab','offline','wipe','back'])
  await g.tap('offline')
  await g.reaches('offline')
  await g.spot('check')
}

test('设置中核对本机文件与更新区 @layout',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open('&sw=1')
  await see(page).toMatchObject({phase:'ready'})
  await settings(g)
  await g.fits(['check','back'])
  const s = await state(page)
  expect(s!.total).toBeGreaterThan(10)
  expect(s!.total).toBe(s!.ready)
  await g.settle()
  await g.capture('installed')
  await g.tap('back')
  await g.reaches('settings')
  g.clean()
})

test('联网检查尚未返回时仍能修复本机副本，迟到的新版可用',async({page},info)=>{
  test.slow()
  const s=await editions()
  const g=new Game(page,info)
  try{
    await open(g,s)
    await settings(g)
    s.swap()
    s.holdUpdate()
    await g.tap('check')
    await expect.poll(s.pending,{timeout:75_000}).toBe(1)
    await see(page).toMatchObject({phase:'checking',ready:s.total,candidate:''})
    await g.tap('back')
    await g.reaches('settings')
    const removed=await page.evaluate(async()=>{
      const keys=await caches.keys()
      if(keys.length!==1)throw new Error(keys.join(','))
      return (await caches.open(keys[0])).delete('./OFL.txt')
    })
    expect(removed).toBe(true)
    await g.tap('offline')
    await g.reaches('offline')
    await expect.poll(()=>state(page),{timeout:12_000}).toMatchObject({phase:'damaged',ready:s.total-1})
    await g.tap('repair')
    await see(page).toMatchObject({phase:'checking',ready:s.total,candidate:''})
    await g.fits(['back'])
    await g.capture('still-checking')
    expect(s.pending()).toBe(1)
    s.releaseUpdate()
    await see(page).toMatchObject({phase:'ready',ready:s.total,candidate:s.next})
    await g.fits(['apply','check','back'])
    expect(s.pending()).toBe(0)
    expect(await g.screen()).toBe('offline')
    g.clean()
  }finally{s.close()}
})

test('修复离线缺件，拒收校验不符的内容，旧版继续可用',async({page},info)=>{
  test.slow()
  const s=await editions()
  const g=new Game(page,info)
  try{
    await open(g,s)
    const key=await page.evaluate(async()=>{
      const keys=await caches.keys()
      expectOne(keys)
      const c=await caches.open(keys[0])
      if(!await c.delete('./OFL.txt')) throw new Error('missing initial license')
      return keys[0]
      function expectOne(list:string[]){if(list.length!==1)throw new Error(list.join(','))}
    })
    await settings(g)
    await see(page).toMatchObject({phase:'damaged',ready:s.total-1})
    s.corrupt(true)
    await g.tap('repair')
    await see(page).toMatchObject({phase:'failed',ready:s.total-1,candidate:''})
    expect(await page.evaluate(async key=>!!(await (await caches.open(key)).match('./OFL.txt')),key)).toBe(false)
    s.corrupt(false)
    await g.tap('repair')
    await see(page).toMatchObject({phase:'ready',ready:s.total})
    s.swap()
    s.corrupt(true)
    await g.tap('check')
    await see(page).toMatchObject({phase:'failed',ready:s.total,candidate:''})
    expect(await page.evaluate(async key=>{
      const c=await caches.open(key)
      return [!!(await c.match('./OFL.txt')),!!(await c.match('./index.html'))]
    },key)).toEqual([true,true])
    expect(await g.screen()).toBe('offline')
    await g.tap('back')
    await g.reaches('settings')
    // Integrity violations can be logged by the browser itself.
    expect(g.errors.filter(e=>!/integrity|digest|load failed|resource|fetch|SRI|checksum|ServiceWorker/i.test(e))).toEqual([])
  }finally{s.close()}
})

test('等待中的新版不打断游戏，另一页和未写完的存档都能阻止重开，离线切换后保留火种',async({page,context},info)=>{
  test.setTimeout(480_000)
  const s=await editions()
  const g=new Game(page,info)
  try{
    await open(g,s)
    await g.tap('letter')
    await g.reaches('letter')
    await g.tap('send-star')
    await g.reaches('sandbox')
    await g.tap('collect')
    await g.reaches('letter')
    await g.spot('add-layer')
    const old=await g.peek()
    expect(old.stage).toBe(1)
    expect(Number(old.joules)).toBeGreaterThan(0)
    s.swap()
    // Simulate the browser's own periodic check during a flight.
    await page.evaluate(async()=>{await (await navigator.serviceWorker.ready).update()})
    await see(page).toMatchObject({build:s.build,candidate:s.next,total:s.total,ready:s.total})
    expect(await g.screen()).toBe('letter')
    await g.tap('back')
    await g.reaches('home')
    await g.fits(['update','set','harbor','inbox','letter'])
    await g.capture('update')
    await g.tap('update')
    await g.reaches('offline')
    await g.fits(['back','apply','check'])
    const tab=await context.newPage()
    await tab.goto(s.home+'companion.html')
    await page.bringToFront()
    await g.tap('apply')
    await see(page).toMatchObject({phase:'busy',build:s.build,candidate:s.next})
    await tab.close()
    await page.evaluate(()=>{
      const store=(window as Browser).infinity!.store
      const settle=store.settled.bind(store)
      store.settled=async()=>{store.settled=settle;return false}
    })
    await g.tap('apply')
    await see(page).toMatchObject({phase:'nosave',build:s.build,candidate:s.next})
    expect(await g.screen()).toBe('offline')
    await g.capture('not-saved')
    const time=await page.evaluate(()=>performance.timeOrigin)
    s.cut()
    await Promise.all([page.waitForEvent('load'),g.tap('apply')])
    await frames(page)
    await see(page).toMatchObject({build:s.next,candidate:'',phase:'ready',total:s.total,ready:s.total})
    expect(await page.evaluate(()=>performance.timeOrigin)).toBeGreaterThan(time)
    await g.tap('letter')
    await g.reaches('letter')
    await g.spot('add-layer')
    expect(await g.peek()).toMatchObject({stage:1,joules:old.joules})
    await g.capture('carried')
    expect(s.requests.filter(f=>!f.endsWith('sw.js') && !f.endsWith('favicon.ico'))).toEqual([])
    // A disconnected background check may log that the worker script was unreachable.
    expect(g.errors.filter(e=>!/service worker|sw\.js|Load failed|ERR_EMPTY_RESPONSE|network connection was lost/i.test(e))).toEqual([])
  }finally{s.close()}
})

test('系统拒绝读取离线接口时仍能启动并进入游戏',async({page},info)=>{
  test.slow()
  await page.addInitScript(()=>{
    Object.defineProperty(navigator,'serviceWorker',{configurable:true,get(){
      throw new DOMException('Storage access denied','SecurityError')
    }})
  })
  const g=await new Game(page,info).open('&sw=1')
  await see(page).toMatchObject({phase:'disabled',ready:0,total:0,candidate:''})
  await g.tap('set')
  await g.reaches('settings')
  await g.tap('offline')
  await g.reaches('offline')
  await g.spot('back')
  expect(await g.peek()).toMatchObject({phase:'disabled',ready:0,total:0})
  await g.tap('back')
  await g.reaches('settings')
  await g.tap('back')
  await g.reaches('home')
  await g.tap('letter')
  await g.reaches('letter')
  await g.tap('send-star')
  await g.reaches('sandbox')
  g.clean()
})

test('已安装引擎损坏时只重取一次，修复后能断网启动', async ({page},info)=>{
  test.slow()
  const s=await editions()
  const g=new Game(page,info)
  const faults:string[]=[]
  page.on('pageerror',error=>faults.push(error.message))
  try{
    await open(g,s)
    await page.waitForFunction(()=>navigator.serviceWorker.controller?.state==='activated')
    const expected=await page.evaluate(async()=>{
      const keys=await caches.keys()
      if(keys.length!==1)throw new Error('unexpected cache list')
      const c=await caches.open(keys[0])
      const engine=(await c.keys()).find(r=>new URL(r.url).pathname.endsWith('.zst'))
      if(!engine)throw new Error('missing installed engine')
      const data=await (await c.match(engine))!.arrayBuffer()
      const digest=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',data)))
      const bytes=new Uint8Array(data)
      bytes[Math.floor(bytes.length/2)]^=0x10
      await c.put(engine,new Response(bytes))
      return {url:engine.url,cache:keys[0],digest}
    })
    const digest=()=>page.evaluate(async ({url,cache})=>{
      const bytes=await (await (await caches.open(cache)).match(url))!.arrayBuffer()
      return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)))
    },expected)
    const broken=await digest()
    expect(broken).not.toEqual(expected.digest)
    const first=s.transfers()
    expect(g.errors).toEqual([])
    // A truncated network replacement must never overwrite the stored entry.
    s.damageEngine(true)
    await page.reload()
    await expect(page.getByRole('button',{name:'再试一次'})).toBeVisible()
    expect(s.transfers()).toBe(first+1)
    await expect(page.locator('#note')).toContainText('引擎读取中断，请联网后重试。')
    expect(await digest()).toEqual(broken)
    // The normal error UI reports precisely the intentional failure to the
    // console. Do not tolerate those messages during a successful recovery.
    const rejected=g.errors.length
    expect(g.errors.filter(e=>!/integrity|digest|checksum|Failed to fetch|引擎读取中断，请联网后重试。/i.test(e))).toEqual([])
    s.damageEngine(false)
    await page.getByRole('button',{name:'再试一次'}).click()
    await frames(page)
    await g.reaches('home')
    expect(s.transfers()).toBe(first+2)
    expect(await digest()).toEqual(expected.digest)
    s.cut()
    await page.reload()
    await frames(page)
    await g.reaches('home')
    expect(await digest()).toEqual(expected.digest)
    expect(s.requests.filter(f=>f.endsWith('.zst'))).toEqual([])
    expect(s.ranges).toHaveLength(0)
    await g.capture('repaired')
    expect(faults).toEqual([])
    expect(g.errors.slice(rejected)).toEqual([])
  }finally{s.close()}
})
