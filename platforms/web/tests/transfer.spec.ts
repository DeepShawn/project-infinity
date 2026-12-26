import { expect, test, type Page } from '@playwright/test'

// Let fetch consume the real URL except for the specific stream that is
// being interrupted. The retry must compile the normal build and run Rust.
type Seen = { requests: RequestCache[] }
async function interrupt(page:Page, times:number) {
  await page.addInitScript((failures:number)=>{
    const raw=window.fetch.bind(window)
    const requests: RequestCache[]=[]
    ;(window as unknown as Seen).requests=requests
    window.fetch=async (input,options)=>{
      const request=new Request(input,options)
      if(!new URL(request.url).pathname.match(/\/infinity_bg-[^/]+\.wasm$/)) return raw(input,options)
      requests.push(request.cache)
      if(requests.length>failures)return raw(input,options)
      const body=new ReadableStream<Uint8Array>({
        start(controller) {
          controller.enqueue(Uint8Array.from([0,97,115,109]))
          controller.error(new TypeError('transfer interrupted'))
        }
      })
      return new Response(body,{headers:{'content-type':'application/wasm'}})
    }
  },times)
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
  expect(await seen(page)).toEqual(['default','no-store'])
})
