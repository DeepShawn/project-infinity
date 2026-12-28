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
    expect(await lit.count()).toBeLessThan(count)
    await expect(page.locator('#loading')).toHaveCSS('opacity','1')
    await expect(page.locator('#frame-count')).toHaveText(String(await lit.count()).padStart(2,'0')+' / '+count)
    await page.screenshot({path:info.outputPath('half.png')})
    server.disconnectEngine()
    await page.waitForFunction(()=>((window as unknown as {infinity?:{frames:number}}).infinity?.frames??0)>3,
      undefined,{timeout:75000})
    await game.reaches('home')
    await expect(lit).toHaveCount(count)
    // The faded caption must not intercept touches on the playable screen.
    expect(await page.locator('#note').evaluate(p=>{
      const b=p.getBoundingClientRect()
      return document.elementFromPoint(b.x+b.width/2,b.y+b.height/2)?.id
    })).toBe('view')
    await game.tap('letter')
    await game.reaches('letter')
    expect(server.transfers()).toBe(2)
    expect(faults).toEqual([])
    expect(game.errors.filter(e=>!/ERR_CONTENT_LENGTH_MISMATCH|network connection was lost|network error|Failed to load resource|load failed/i.test(e))).toEqual([])
  } finally { server.close() }
})
