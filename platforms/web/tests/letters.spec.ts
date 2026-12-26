import {expect, test, type Page} from '@playwright/test'
import {Game} from './game'
import {editor, form} from './loom-tools'

type Reader = Window & {
  infinity?: {frames: number, game: {stats(): string}}
  pages: {frames:number,cache:RequestCache,hidden:boolean}[]
  release?: () => void
}

async function interrupt(page:Page, failTwice:boolean) {
  await page.addInitScript(block=>{
    const w=window as unknown as Reader
    w.pages=[]
    const fetchReal=window.fetch.bind(window)
    window.fetch=async(input,init)=>{
      const request=new Request(input,init)
      if(!/\/letters-[\w-]+\.otf$/.test(new URL(request.url).pathname))return fetchReal(input,init)
      w.pages.push({frames:w.infinity?.frames??0,cache:request.cache,hidden:document.getElementById('wait')!.classList.contains('gone')})
      if(w.pages.length===1){
        // Keep the stream unavailable until the player has changed a puzzle.
        if(!block)await new Promise<void>(ok=>{w.release=ok})
        throw new TypeError('interrupted')
      }
      if(block)throw new TypeError('still offline')
      return fetchReal(input,init)
    }
  },failTwice)
}
const attempts=(p:Page)=>p.evaluate(()=>(window as unknown as Reader).pages)
const chars=(p:Page)=>p.evaluate(()=>JSON.parse((window as unknown as Reader).infinity!.game.stats()).characters as number)

test('先读点阵再补字形，触区与草图不移动 @gpu',async({page},info)=>{
  await interrupt(page,false)
  const g=await new Game(page,info).open()
  const start=await chars(page)
  expect(start).toBeGreaterThan(200)
  expect(start).toBeLessThan(800)
  await editor(g)
  await g.tap('loom-more:0')
  await expect.poll(()=>form(g)).toMatchObject({lengths:[5,7,10]})
  const changed=await form(g)
  await g.tap('loom-help')
  const close=await g.spot('loom-close')
  await g.settle()
  await g.capture('dots')
  const requests=await attempts(page)
  expect(requests).toHaveLength(1)
  expect(requests[0]!.frames).toBeGreaterThanOrEqual(3)
  expect(requests[0]!.hidden).toBe(true)
  expect(await chars(page)).toBe(start)
  await page.evaluate(()=>(window as unknown as Reader).release!())
  await expect.poll(()=>chars(page),{timeout:60_000}).toBeGreaterThan(1600)
  expect((await attempts(page)).map(x=>x.cache)).toEqual(['default','reload'])
  expect(await g.spot('loom-close')).toEqual(close)
  await g.capture('curves')
  await g.tap('loom-close')
  await expect.poll(()=>form(g)).toEqual(changed)
  g.clean()
})

test('两次字库传输都失败后仍能改线和撤销',async({page},info)=>{
  await interrupt(page,true)
  const g=await new Game(page,info).open()
  await editor(g)
  await expect.poll(()=>attempts(page)).toHaveLength(2)
  const first=await form(g)
  await g.tap('loom-port:0')
  await g.tap('loom-port:1')
  await expect.poll(()=>form(g)).toMatchObject({period:1,goal:null,wire:[1,0,5,4,3,2]})
  await g.tap('loom-undo')
  await expect.poll(()=>form(g)).toMatchObject({wire:first.wire,period:first.period,goal:first.goal})
  expect((await attempts(page)).map(x=>x.cache)).toEqual(['default','reload'])
  expect(await chars(page)).toBeLessThan(800)
  g.clean()
})
