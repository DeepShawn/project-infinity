import { expect } from '@playwright/test'
import { Game } from './game'

const settings = (g:Game) => g.peek() as unknown as Promise<{ dial:number[] }>

export async function tune(g:Game,j:number,value:number) {
  const id='echo-dial:'+j
  const low=j===2?0:1, high=j===2?144:320
  const previous=(await settings(g)).dial[j]!
  if(previous===value) return
  const r=await g.spot(id)
  const x=r.x+r.w*(value-low)/(high-low)
  await g.page.touchscreen.tap(x,r.y+r.h*.5)
  await expect.poll(async ()=>Math.abs((await settings(g)).dial[j]!-value)).toBeLessThanOrEqual(2)
  // On narrow screens there are more notches than physical columns.
  for(let step=0;step<2;step++) {
    const actual=(await settings(g)).dial[j]!
    if(actual===value) break
    await g.tap((actual<value?'echo-inc:':'echo-dec:')+j)
    await expect.poll(async ()=>(await settings(g)).dial[j]).not.toBe(actual)
  }
  await expect.poll(async ()=>(await settings(g)).dial[j]).toBe(value)
}
