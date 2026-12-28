import {expect} from '@playwright/test'
import type {Game} from './game'

export type Film = {
  taps:number; count:number; error:number; span:number[]; clear:boolean
  chosen:number; choices:number[]; lights:number[][]; saved:boolean
  notes:boolean; miss:boolean
}

export async function film(g:Game){
  const report = await g.peek() as unknown as {develop:Film|null}
  return report.develop
}

export async function choose(g:Game,index:number){
  await g.tap('plate-shift:'+index)
}

export async function compare(g:Game, bad=false){
  await g.tap('plate-develop')
  await expect.poll(async()=> (await film(g))?.choices.length).toBe(7)
  const photo=(await film(g))!
  const aligned=(row:number[])=>row.every(k=>k===1)
  expect(photo.lights.filter(aligned)).toHaveLength(1)
  const i=photo.lights.findIndex(aligned)
  const hit=photo.choices[i]!
  if(bad){
    const miss=photo.lights.findIndex(row=>row.reduce((a,b)=>a+b,0)===2)
    expect(miss).toBeGreaterThanOrEqual(0)
    await g.tap('plate-depth:'+miss)
    await g.tap('plate-save')
    await expect.poll(()=>film(g)).toMatchObject({miss:true,saved:false})
  }
  await g.tap('plate-depth:'+i)
  await expect.poll(()=>film(g)).toMatchObject({chosen:hit})
  await g.tap('plate-save')
  await expect.poll(()=>film(g)).toMatchObject({saved:true})
  return hit
}

export async function expose(g:Game,pattern:number[]) {
  let taps=0
  let last=1
  for (const i of pattern){
    await choose(g,i)
    taps^=1<<i
    await expect.poll(()=>film(g)).toMatchObject({taps})
    const state=(await film(g))!
    expect(state.error).toBeLessThanOrEqual(last)
    expect(state.error).toBeCloseTo(Math.hypot(...state.span)/16,12)
    last=state.error
  }
  return (await film(g))!
}

// Touch the same two camera stations on both sides of the desktop transfer.
// Other games may have left more telescopes since the print was taken.
export async function starPrint(g:Game,first:boolean) {
  await g.tap('braid')
  await g.reaches('braid')
  await g.tap('seventh')
  await g.reaches('meridian')
  await expect.poll(()=>g.peek()).toMatchObject({ready:true,possible:1})
  if (first) {
    await expect.poll(()=>g.peek()).toMatchObject({sites:2,saved:-1,second:-1})
    const line=await g.spot('star-focus')
    await g.page.touchscreen.tap(line.x+line.w*48/84,line.y+line.h*.5)
    await expect.poll(()=>g.peek()).toMatchObject({focus:48,lights:3})
    await g.tap('star-print')
  }
  await expect.poll(()=>g.peek()).toMatchObject({focus:48,confirmed:true})
  await g.tap('star-dither')
  if(first) {
    const frame=await expose(g,[0,5,10,15])
    expect(frame.clear).toBe(true)
    expect(await compare(g)).toBe(54)
  }
  await expect.poll(()=>film(g)).toMatchObject({taps:0x8421,chosen:54,saved:true})
  const print=await film(g)
  await g.settle(1.4)
  await g.capture(first?'sent-star':'returned-star')
  await g.tap('plate-save')
  await expect.poll(()=>film(g)).toBeNull()
  await g.tap('star-back')
  await g.reaches('braid')
  await g.tap('seam-back')
  await g.reaches('home')
  return print
}
