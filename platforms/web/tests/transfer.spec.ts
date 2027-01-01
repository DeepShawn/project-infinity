import { expect, test, type Page } from '@playwright/test'
import { editions } from './editions'
import { Game } from './game'

// Let fetch consume the real URL except for the specific stream that is
// being interrupted. The retry must compile the normal build and run Rust.
type Seen = { requests: RequestCache[] }
async function interrupt(page:Page, times:number, corrupt = false) {
  await page.addInitScript(({failures,corrupt})=>{
    const raw=window.fetch.bind(window)
    const requests: RequestCache[]=[]
    ;(window as unknown as Seen).requests=requests
    window.fetch=async (input,options)=>{
      const request=new Request(input,options)
      if(!new URL(request.url).pathname.match(/\/infinity_bg-[^/]+\.zst$/)) return raw(input,options)
      requests.push(request.cache)
      if(requests.length>failures)return raw(input,options)
      if(corrupt) {
        const response=await raw(input,options)
        const wire=new Uint8Array(await response.arrayBuffer())
        wire[wire.length-1] ^= 1
        return new Response(wire)
      }
      const body=new ReadableStream<Uint8Array>({
        start(controller) {
          controller.enqueue(Uint8Array.from([0,97,115,109]))
          controller.error(new TypeError('transfer interrupted'))
        }
      })
      return new Response(body,{headers:{'content-type':'application/octet-stream'}})
    }
  },{failures:times,corrupt})
}
const seen=(p:Page)=>p.evaluate(()=>(window as unknown as Seen).requests)

test('Wasm 响应流中途断开，游戏与实验室各只重读一次',async({page})=>{
  test.slow()
  const errors:string[]=[]
  page.on('pageerror',e=>errors.push(e.message))
  await interrupt(page,1)
  await page.goto('./?tier=0&gpu=webgl')
  await page.waitForFunction(()=>((window as unknown as {infinity?:{frames:number}}).infinity?.frames??0)>3)
  expect(await seen(page)).toEqual(['default','no-store'])
  await page.goto('./lab.html')
  await page.waitForFunction(()=>(window as unknown as {lab?:{done:boolean}}).lab?.done,null,{timeout:90000})
  await expect(page.locator('#score')).toContainText('全部成立')
  expect(await seen(page)).toEqual(['default','no-store'])
  expect(errors).toEqual([])
})

test('连续两次传输失败会提供手动重试入口',async({page})=>{
  await interrupt(page,2)
  await page.goto('./?gpu=webgl&tier=0')
  await expect(page.getByRole('button',{name:'再试一次'})).toBeVisible()
  await expect(page.locator('#note')).toContainText('引擎读取中断，请联网后重试。')
  expect(await seen(page)).toEqual(['default','no-store'])
})

test('引擎最后一段损坏时拒绝旧数据并从零重试', async ({page})=>{
  test.slow()
  const errors:string[]=[]
  page.on('pageerror',e=>errors.push(e.message))
  await interrupt(page,1,true)
  await page.goto('./?tier=0&gpu=webgl')
  await page.waitForFunction(()=>((window as unknown as {infinity?:{frames:number}}).infinity?.frames??0)>3)
  expect(await seen(page)).toEqual(['default','no-store'])
  expect(errors).toEqual([])
})

test('缺少流式编译接口时用完整模块启动，只下载一遍', async ({page})=>{
  test.slow()
  const failures:string[]=[]
  page.on('pageerror',error=>failures.push(error.message))
  await interrupt(page,0)
  await page.addInitScript(()=>{
    Object.defineProperty(WebAssembly,'compileStreaming',{value:undefined,configurable:true})
  })
  await page.goto('./?tier=0&gpu=webgl')
  const ready=await page.waitForFunction(()=>{
    const view=(window as unknown as {infinity?:{frames:number;game:{screen():string}}}).infinity
    if(!view||view.frames<3)return false
    return view.game.screen()
  })
  expect(await ready.jsonValue()).toBe('home')
  expect(await seen(page)).toEqual(['default'])
  expect(failures).toEqual([])
})

test('实际下载一半时进度可见，断开 HTTP 连接后只重新下载一次', async ({page},info)=>{
  test.slow()
  const server=await editions()
  const game=new Game(page,info)
  const faults:string[]=[]
  page.on('pageerror',e=>faults.push(e.message))
  try {
    server.holdHalf()
    await page.goto(server.home+'?tier=0&gpu=webgl',{waitUntil:'domcontentloaded'})
    const arc=page.locator('#arc')
    await expect(arc).toBeVisible()
    // The transfer receives 90% of the circle. Half a file advances it by 45%.
    await expect.poll(()=>arc.evaluate(node=>parseFloat((node as SVGCircleElement).style.strokeDashoffset)),
      {timeout:30000}).toBeCloseTo(0.55,3)
    expect(server.transfers()).toBe(1)
    const ring=page.locator('#ticks path')
    const lit=page.locator('#ticks .lit')
    const count=await ring.count()
    await expect.poll(()=>lit.count()).toBeGreaterThan(0)
    await expect(page.locator('#loading')).toHaveCSS('opacity','1')
    // The decoder can finish another frame between two Playwright calls
    // while the HTTP stream is held. Read the marks and caption in one turn.
    const snapshot=()=>page.locator('#frame-count').evaluate(label=>({
      marks:Array.from(document.querySelectorAll('#ticks path'),p=>p.classList.contains('lit')),
      text:label.textContent,
    }))
    const half=await snapshot()
    const done=half.marks.filter(Boolean).length
    expect(done).toBeGreaterThan(0)
    expect(done).toBeLessThan(count)
    expect(half.marks).toEqual(Array.from({length:count},(_,i)=>i<done))
    expect(half.text).toBe(String(done).padStart(2,'0')+' / '+count)
    await page.screenshot({path:info.outputPath('half.png')})
    server.disconnectEngine()
    await page.waitForFunction(()=>((window as unknown as {infinity?:{frames:number}}).infinity?.frames??0)>3,
      undefined,{timeout:75000})
    await game.reaches('home')
    await expect(lit).toHaveCount(count)
    expect(await snapshot()).toEqual({marks:Array<boolean>(count).fill(true),text:String(count).padStart(2,'0')+' / '+count})
    // The faded caption must not intercept touches on the playable screen.
    expect(await page.locator('#note').evaluate(p=>{
      const b=p.getBoundingClientRect()
      return document.elementFromPoint(b.x+b.width/2,b.y+b.height/2)?.id
    })).toBe('view')
    await game.tap('letter')
    await game.reaches('letter')
    expect(server.transfers()).toBe(2)
    expect(server.ranges).toHaveLength(1)
    expect(server.ranges[0].sent).toBe(server.ranges[0].total)
    expect(faults).toEqual([])
    expect(game.errors.filter(e=>!/ERR_CONTENT_LENGTH_MISMATCH|network connection was lost|network error|Failed to load resource|load failed/i.test(e))).toEqual([])
  } finally { server.close() }
})

test('实际下载中断后只接收上一个完整分段之后的字节 @range', async ({page},info)=>{
  test.slow()
  const server=await editions()
  const game=new Game(page,info)
  const seen:number[]=[]
  page.on('response',r=>{if(r.url().endsWith('.zst'))seen.push(r.status())})
  try {
    server.holdHalf('range')
    await page.goto(server.home+'?tier=0&gpu=webgl',{waitUntil:'domcontentloaded'})
    await expect.poll(()=>page.locator('#arc').evaluate(node=>parseFloat((node as SVGCircleElement).style.strokeDashoffset))).toBeCloseTo(.55,3)
    const flags=page.locator('#ticks .lit')
    await expect.poll(()=>flags.count()).toBeGreaterThan(0)
    await flags.first().evaluate(node=>{node.setAttribute('data-first','kept')})
    await page.screenshot({path:info.outputPath('partial.png')})
    server.disconnectEngine()
    await expect(page.locator('#reading')).toContainText('续传')
    expect(seen).toEqual([200,206])
    expect(server.transfers()).toBe(2)
    expect(server.ranges.length).toBe(1)
    const {at,sent,total}=server.ranges[0]
    expect(at).toBeGreaterThan(total*.30)
    expect(at).toBeLessThanOrEqual(Math.floor(total/2))
    expect(sent+at).toBe(total)
    await expect(page.locator('#reading')).toHaveText(`从 ${Math.floor(at / 1024)} KiB 续传`)
    await page.screenshot({path:info.outputPath('continuation.png')})
    server.continueEngine()
    await game.ready()
    await game.reaches('home')
    await expect(flags.first()).toHaveAttribute('data-first','kept')
    expect(await flags.count()).toBe(await page.locator('#ticks path').count())
    await game.tap('wiki')
    const reader=page.frameLocator('dialog.handbook iframe')
    await reader.locator('#q').fill('续传')
    await expect(reader.locator('#offline')).toBeVisible()
    await reader.locator('#q').fill('刻度')
    await expect(reader.locator('#offline')).toBeVisible()
    await expect(reader.locator('#offline')).toContainText('两圈进度可以不同')
    await page.getByRole('button',{name:'返回游戏'}).tap()
    await game.tap('letter')
    await game.reaches('letter')
    expect(game.errors.filter(e=>!/ERR_CONTENT_LENGTH_MISMATCH|network connection was lost|network error|Failed to load resource|load failed/i.test(e))).toEqual([])
    console.log('实际续传', JSON.stringify({at,sent,total}))
  } finally {server.close()}
})

test('拒绝错位或再次截断的续传，保留手动重试 @range', async({page})=>{
  test.slow()
  for(const kind of ['wrong','short'] as const){
    const server=await editions()
    try {
      server.holdHalf(kind)
      await page.goto(server.home+'?tier=0&gpu=webgl',{waitUntil:'domcontentloaded'})
      await expect.poll(()=>page.locator('#arc').evaluate(node=>parseFloat((node as SVGCircleElement).style.strokeDashoffset))).toBeCloseTo(.55,3)
      await expect.poll(()=>page.locator('#ticks .lit').count()).toBeGreaterThan(0)
      server.disconnectEngine()
      await expect(page.getByRole('button',{name:'再试一次'})).toBeVisible()
      await expect(page.locator('#note')).toContainText('引擎读取中断，请联网后重试。')
      expect(server.transfers()).toBe(2)
      expect(server.ranges).toHaveLength(1)
    } finally {server.close()}
  }
})

test('解压线程不可用或中途退出仍能启动，完成后释放 @range', async({page},info)=>{
  test.slow()
  // Observe the actual Worker boundary, including its lifetime. Do not
  // substitute decoded bytes or stub any Wasm or graphics functions.
  await page.addInitScript(()=>{
      const state={created:0,requests:0,done:0,retired:0}
      const masks:number[]=[]
      ;(window as unknown as {masks:number[]}).masks=masks
      const selected=new URL(location.href).searchParams.get('inflate')
      ;(window as unknown as {inflation:typeof state}).inflation=state
      window.Worker=new Proxy(Worker,{
        construct(Target,args){
          if(args[1]?.name!=='infinity-inflate')return Reflect.construct(Target,args)
          state.created++
          if(selected==='blocked')throw new DOMException('disabled','SecurityError')
          const task:Worker=Reflect.construct(Target,args)
          task.addEventListener('message',()=>state.done++)
          const post=task.postMessage.bind(task)
          task.postMessage=(m:unknown)=>{
            masks.push((m as {mask?:number}).mask ?? 0)
            state.requests++
            if((state.requests===2 && selected==='exit') || (state.requests===19 && selected==='late')){
              stop()
              return
            }
            post(m)
          }
          const stop=task.terminate.bind(task)
          task.terminate=()=>{state.retired++;stop()}
          return task
        },
      })
  })
  for (const mode of ['normal','blocked','exit','late'] as const) {
    const game=new Game(page,info)
    await game.open('&inflate='+mode)
    await game.reaches('home')
    const n=await page.locator('#ticks path').count()
    await expect(page.locator('#ticks .lit')).toHaveCount(n)
    const state=await page.evaluate(()=>(window as unknown as {inflation:unknown}).inflation)
    const sent=await page.evaluate(()=>(window as unknown as {masks:number[]}).masks)
    if (mode==='blocked') expect(sent).toEqual([])
    else {
      // The first group restores magic. Worker failures at groups 2
      // and 19 exercise both an early and a long filtered prefix.
      expect(sent[0]).toBe(4)
      expect(sent[1]).toBe(3)
      if (mode==='late') expect(sent[18]).toBe(3)
      if (mode==='normal') expect(sent.at(-1)).toBe(0)
    }
    expect(state).toEqual(mode==='blocked'?{created:1,requests:0,done:0,retired:0}:
      mode==='exit'?{created:1,requests:2,done:1,retired:1}:
      mode==='late'?{created:1,requests:19,done:18,retired:1}:{created:1,requests:n,done:n,retired:1})
    game.clean()
  }
})
