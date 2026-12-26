import { expect } from '@playwright/test'
import type { Game } from './game'
import { walk } from './walk'
import { readFile } from 'node:fs/promises'

export const separate=[1,0,3,2,5,4]
export const route=[3,4,5,0,1,2]
export const ids=(name:string,n=3)=>Array.from({length:n},(_,i)=>name+':'+i)
export const authorControls=['loom-back','loom-help',...ids('loom-span'),...ids('loom-less'),...ids('loom-more'),
  ...ids('loom-port',6),'loom-next','loom-play','loom-send','loom-undo']
export type Form={wire?:number[],guest:boolean,lengths:number[],period?:number,goal:number|null,
  selected?:number,ratio?:number,solutions?:number,tested:boolean,post:boolean,help:boolean}
export type Reading={links:number[],met:boolean,stamped:boolean,horizon:number|null,period:number,
  ratio:number,parts:number[],path:number[]}
export const form=async(g:Game)=>g.peek() as unknown as Promise<Form>
export const reading=async(g:Game)=>(await g.peek()).meter as unknown as Reading|null

export async function editor(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('loom')
  await g.reaches('loom')
  await g.spot('loom-play')
}
export async function enter(g:Game){
  await g.tap('loom-play')
  await g.reaches('chamber')
  await expect.poll(async()=>(await g.peek()).tick).toBeGreaterThan(4)
  await g.tap('ruler')
  await g.spot('ruler-back')
}
export async function solve(g:Game,a:number,touch:boolean,tag:string){
  await enter(g)
  expect(await reading(g)).toMatchObject({links:separate,met:false,stamped:false,horizon:3*a})
  const start=Number((await g.peek()).tick)
  await g.tap('ruler-stamp')
  await expect.poll(async()=>(await g.peek()).tick).toBe(start+1)
  expect((await reading(g))?.stamped).toBe(false)
  for(const i of [0,3,2,5,4,1])await g.tap('ruler-port:'+i)
  await expect.poll(()=>reading(g)).toMatchObject({links:route,met:true,period:3,ratio:8,path:[0,2,4,0]})
  const r=(await reading(g))!
  expect(r.parts).toHaveLength(4)
  for(const [i,v] of [a,7,5,a/4].entries())expect(r.parts[i]).toBeCloseTo(v,8)
  expect(r.horizon).toBeCloseTo(a+(7+5+a/4)*8/7,8)
  await g.capture(tag+'-loop')
  await g.tap('ruler-stamp')
  await expect.poll(()=>reading(g)).toMatchObject({stamped:true})
  expect((await g.peek()).tick).toBe(start+5)
  await g.tap('ruler-stamp')
  await walk(g,touch)
  await g.tap('next')
  await g.reaches('loom')
  await expect.poll(()=>form(g)).toMatchObject({tested:true})
  return r
}
export async function exportCard(g:Game,path:string){
  await g.tap('loom-send')
  await g.spot('loom-file')
  const download=g.page.waitForEvent('download')
  await g.tap('loom-file')
  const d=await download
  expect(d.suggestedFilename()).toBe('three-halls.infinity')
  await d.saveAs(path)
  const b=await readFile(path)
  expect(b.length).toBeLessThan(64)
  expect(b.includes(Buffer.from('WEFT'))).toBe(true)
  expect(b.includes(Buffer.from('WARP'))).toBe(false)
  return b
}
