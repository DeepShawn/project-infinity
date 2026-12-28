import { expect,test } from '@playwright/test'
import { Game } from './game'

type Call = {
  round:number
  cuts:number
  anchor:number
  energy:number
  before:number|null
  ratio:number|null
  landed:boolean
  bars:(number|null)[]
}
type Reading = { ready:boolean; found:number; choice:number; solved:boolean; duet:Call|null }
export const reading=(g:Game)=> g.peek() as unknown as Promise<Reading>
export async function call(g:Game, state:Partial<Call>,more:Partial<Omit<Reading,'duet'>>={}){
  await expect.poll(()=>reading(g)).toMatchObject({ready:true,duet:state,...more})
  return (await reading(g)).duet!
}

// Same measurements as the chart. No solution or emitter coordinates.
export function peak(data:Call){
  expect(data.bars).toHaveLength(35)
  const values=data.bars.map(v=>v??-Infinity)
  const high=Math.max(...values)
  expect(high).toBeGreaterThan(0)
  return values.indexOf(high)
}
export async function column(g:Game,i:number){
  const s=await g.spot('duet-bars')
  const x=s.x+s.w*(i+.5)/35, y=s.y+s.h/2
  if(test.info().project.name==='desktop')await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
  await expect.poll(()=>reading(g)).toMatchObject({choice:i})
}
export async function calibratedCoast(g:Game,first:boolean){
  await g.tap('braid')
  await g.reaches('braid')
  await g.tap('phase-sea')
  await g.reaches('ripple')
  await g.tap('reverse')
  await g.reaches('undertow')
  await g.tap('return-room:0')
  if(first){
    await g.tap('return-ears:1')
    await expect.poll(()=>g.peek()).toMatchObject({room:0,stereo:true,found:1,ready:true})
    const s=await g.spot('return-grid')
    await g.page.touchscreen.tap(s.x+s.w*.5,s.y+s.h*1.5/7)
    await expect.poll(()=>g.peek()).toMatchObject({choice:7,solved:true})
    await g.tap('return-save')
  }
  await expect.poll(()=>g.peek()).toMatchObject({ready:true,saved:true,choice:7,room:0})
  await g.tap('return-duet')
  const mixed=await call(g,{round:first?1:2,anchor:-1,cuts:0,landed:false},{found:0})
  if(first){
    const anchor=peak(mixed)
    await column(g,anchor)
    await g.tap('duet-cut')
    const clean=await call(g,{anchor,cuts:1},{found:1})
    await column(g,peak(clean))
    await g.tap('duet-confirm')
    await call(g,{landed:true})
    await g.tap('duet-next')
  }
  const next=await call(g,{round:2,anchor:-1,cuts:0,landed:false},{found:0})
  expect(next.bars.every(Number.isFinite)).toBe(true)
  await g.tap('return-end')
  await expect.poll(()=>g.peek()).toMatchObject({cursor:144,playing:false})
  await g.capture(first?'sent-tape':'returned-tape')
  await g.tap('duet-exit')
  await expect.poll(()=>reading(g)).toMatchObject({duet:null,ready:true})
  await g.tap('return-back')
  await g.reaches('ripple')
  await g.tap('wave-back')
  await g.reaches('braid')
  await g.tap('seam-back')
  await g.reaches('home')
  return next
}
