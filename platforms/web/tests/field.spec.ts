import {expect, test} from '@playwright/test'
import {Game} from './game'

type Move = 'read' | 'slide' | 'pinch' | 'cancel'
const dialog = 'dialog.handbook'
async function hold(g:Game, name:string, gesture:Move='read', proof?:string) {
  const p=g.page
  const s=await g.spot(name)
  const x=s.x+s.w/2, y=s.y+s.h/2
  if (test.info().project.use.hasTouch && test.info().project.use.browserName!=='webkit') {
    const c=await p.context().newCDPSession(p)
    try {
      const send = (type:'touchStart'|'touchMove'|'touchEnd'|'touchCancel', touchPoints:{id:number,x:number,y:number}[]) =>
        c.send('Input.dispatchTouchEvent',{type,touchPoints})
      const a={id:1,x,y}
      await send('touchStart',[a])
      if(gesture==='pinch') await send('touchStart',[a,{id:2,x:x+68,y:y+52}])
      await p.waitForTimeout(850)
      if (proof) await p.screenshot({path:test.info().outputPath(proof)})
      if(gesture==='slide') {
        await send('touchMove',[{...a,x:x+88}])
        await send('touchMove',[a])
      }
      await send(gesture==='cancel'?'touchCancel':'touchEnd',[])
    } finally {
      await c.detach()
    }
  } else {
    await p.mouse.move(x,y)
    await p.mouse.down()
    await p.waitForTimeout(850)
    if (proof) await p.screenshot({path:test.info().outputPath(proof)})
    if(gesture==='slide') {
      await p.mouse.move(x+70,y)
      await p.mouse.move(x,y)
    }
    await p.mouse.up()
  }
}

async function read(g:Game, key:string) {
  const frame=g.page.frameLocator(dialog+' iframe')
  await expect(frame.locator('html.inside')).toHaveCount(1)
  await expect(frame.locator('#'+key+' h3')).toBeInViewport()
  await expect(frame.locator('details[open]')).toHaveCount(0)
  await expect(frame.locator('a[href^="./#w="]')).toHaveCount(0)
  await expect(frame.locator('a[href="./lab.html"]')).toHaveCount(0)
  const before=await g.peek()
  const frames=await g.frames()
  await g.page.waitForTimeout(315)
  expect(await g.frames()).toBe(frames)
  expect(await g.peek()).toEqual(before)
  return frame
}
async function close(g:Game) {
  await g.page.locator(dialog+' button').click()
  await expect(g.page.locator(dialog)).toHaveCount(0)
}

test('随手查 · 松手在浏览器队列里耽搁五秒仍是轻点',async({page,browserName},info)=>{
  test.skip(browserName!=='chromium','通过 Chromium 调试协议暂停事件派发')
  const g=new Game(page,info)
  await page.goto('./?gpu=paper')
  await g.ready()
  expect((await g.stats()).backend).toBe('Canvas2D')
  await g.tap('armillary')
  await g.reaches('armillary')
  const r=await g.spot('orbit-back')
  const c=await page.context().newCDPSession(page)
  try {
    await c.send('Debugger.enable')
    const record=await page.evaluateHandle(()=>{
      const log:{type:string,id:number,when:number,handled:number,trusted:boolean}[]=[]
      const stamp=(e:PointerEvent)=>log.push({
        type:e.type,id:e.pointerId,when:e.timeStamp,handled:performance.now(),trusted:e.isTrusted,
      })
      window.addEventListener('pointerdown',stamp,{capture:true,once:true})
      // Pause after physical release and before the game's handler. This
      // keeps the renderer idle and leaves the event and its clock intact.
      window.addEventListener('pointerup',e=>{
        debugger
        stamp(e)
      },{capture:true,once:true})
      return log
    })
    const resumed=new Promise<boolean>(resolve=>{
      c.once('Debugger.paused',()=>{
        setTimeout(()=>void c.send('Debugger.resume').then(()=>resolve(true),()=>resolve(false)),5300)
      })
    })
    const press=c.send('Input.dispatchTouchEvent',{type:'touchStart',timestamp:Date.now()/1000,
      touchPoints:[{id:1,x:r.x+r.w/2,y:r.y+r.h/2}]})
    const release=new Promise<void>(resolve=>setTimeout(resolve,90)).then(async()=>{
      await c.send('Input.dispatchTouchEvent',{type:'touchEnd',timestamp:Date.now()/1000,touchPoints:[]})
    })
    await Promise.all([press,release])
    expect(await resumed).toBe(true)
    const events=await record.jsonValue()
    await record.dispose()
    console.log('delayed pointerup',JSON.stringify(events),'screen',await g.screen(),'readers',await page.locator(dialog).count())
    expect(events.map(e=>e.type)).toEqual(['pointerdown','pointerup'])
    const a=events[0]!,b=events[1]!
    expect(a.trusted&&b.trusted&&a.id===b.id).toBe(true)
    expect(a.handled-a.when).toBeLessThan(5000)
    expect(b.handled-b.when).toBeGreaterThan(5000)
    expect(b.when-a.when).toBeGreaterThan(0)
    expect(b.when-a.when).toBeLessThan(600)
    await expect(page.locator(dialog)).toHaveCount(0,{timeout:3000})
    await g.reaches('home')
    g.clean()
  } finally {
    await c.detach()
  }
})

test('随手查 · 长按暂停先读醒来，短按仍进暂停菜单 @layout @gpu',async({page},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(()=>g.peek()).toMatchObject({level:'醒来',paused:false})
  await hold(g,'pause','read','hold.png')
  const card=await read(g,'room-wake')
  const state=await g.peek()
  expect(state.paused).toBe(false)
  await expect(card.locator('#room-wake h3')).toBeVisible()
  const where=await card.locator('#room-wake h3').evaluate(el=>{
    const r=el.getBoundingClientRect()
    return {visible:r.top>=0&&r.bottom<=innerHeight, fits:document.documentElement.scrollWidth<=innerWidth}
  })
  expect(where).toEqual({visible:true,fits:true})
  // WebKit screenshot preparation inserts a style element in every frame.
  // The book forbids it. Keep real CSP errors visible to g.clean().
  if(info.project.use.browserName!=='webkit') await page.screenshot({path:info.outputPath('field.png')})
  await card.locator('#room-wake .pin').click()
  await expect(card.locator('#bookmark')).toHaveAttribute('href','#room-wake')
  await card.locator('#room-wake details:not(.answer) summary').click()
  await expect(card.locator('#room-wake .answer p')).toBeHidden()
  await close(g)
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(Number(state.tick))
  await g.tap('pause')
  await g.spot('room-wiki')
  expect(await g.peek()).toMatchObject({paused:true,level:'醒来'})
  await expect(page.locator(dialog)).toHaveCount(0)
  g.clean()
})

test('随手查 · 手指滑开、被接管或加第二指都不退场',async({page,browserName},info)=>{
  const g=await new Game(page,info).open()
  await g.tap('armillary')
  await g.tap('orbit-mode:1')
  await g.tap('port:1')
  await expect.poll(()=>g.peek()).toMatchObject({count:1,port:1})
  const gestures:Move[]=browserName==='chromium'?['slide','cancel','pinch']:['slide']
  for(const gesture of gestures){
    await hold(g,'orbit-back',gesture)
    await g.settle()
    expect(await g.screen()).toBe('armillary')
    expect(await g.peek()).toMatchObject({count:1,port:1})
    await expect(page.locator(dialog)).toHaveCount(0)
  }
  await hold(g,'orbit-back')
  await read(g,'triangle')
  await close(g)
  await g.tap('port:2')
  await expect.poll(()=>g.peek()).toMatchObject({count:2,port:2})
  g.clean()
})

test('随手查 · 同一枚返回箭头跟着星盘切换章节 @desktop',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('armillary')
  for (const [i,name] of ['map','triangle','spin','mail'].entries()){
    if(i) await g.tap('orbit-mode:'+i)
    await g.spot('orbit-back')
    if (i%2) await hold(g,'orbit-back')
    else await page.keyboard.press('F1')
    await read(g,name)
    await close(g)
    expect(await g.screen()).toBe('armillary')
  }
  await g.tap('orbit-back')
  await g.reaches('home')
  g.clean()
})

test('随手查 · 从底片到寄信，攻略页随仪器变，圈数保留',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('wiki')
  const book=page.frameLocator(dialog+' iframe')
  await book.locator('#q').fill('藏书码')
  await book.locator('#library a[href^="./#w="]').click()
  await expect.poll(async()=>(await g.peek()).library,{timeout:60000}).toMatchObject({phase:'plan',ready:true})
  await g.tap('shelf-more')
  await expect.poll(async()=>(await g.peek()).library).toMatchObject({turns:[2,0]})
  await hold(g,'back')
  await read(g,'library')
  const sent=(await g.peek()).library
  await close(g)
  await g.spot('shelf-more')
  expect((await g.peek()).library).toEqual(sent)
  await g.tap('back')
  await expect.poll(async()=>(await g.peek()).glass,{timeout:60000}).toMatchObject({phase:'fixed',stopped:true})
  await hold(g,'back')
  await read(g,'parallax')
  await close(g)
  await g.spot('glass-library')
  g.clean()
})
