import { expect } from '@playwright/test'
import type { Game } from './game'

export async function walk(g:Game, touch:boolean) {
  await expect.poll(async()=> (await g.peek()).meter).toBeNull()
  if(!touch) {
    await g.page.keyboard.down('w')
    try { await expect.poll(async()=> (await g.peek()).done).toBe(true) }
    finally { await g.page.keyboard.up('w') }
    return
  }
  const {width,height}=g.page.viewportSize()!
  const channel=await g.page.context().newCDPSession(g.page)
  const stick=(type:'touchStart'|'touchMove'|'touchEnd',y:number)=>channel.send('Input.dispatchTouchEvent',{
    type,touchPoints:type==='touchEnd'?[]:[{id:1,x:width*0.21,y:height*y}],
  })
  await stick('touchStart',0.78)
  try {
    await stick('touchMove',0.60)
    await expect.poll(async()=> (await g.peek()).done).toBe(true)
  } finally {
    await stick('touchEnd',0)
    await channel.detach()
  }
}
