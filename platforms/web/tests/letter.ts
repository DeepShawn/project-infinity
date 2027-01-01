import {expect} from '@playwright/test'
import {Game} from './game'

type Ink={
  phase:string,time:number,paused:boolean,duration:number,side:number,city:string,year:number,
  homes:number,walls:number,ink:number,town:number,hit:number,north:number[],south:number[],
  aligned:number[],shift:number,matches:number,trials:number,solved:boolean,state:string,
  blue:number,dye:string,ready:boolean,received:boolean,adding:boolean,cover:boolean,view:number
}
export const read=async(g:Game)=>await g.peek() as unknown as Ink
export const top=['back','wind-head']
export const paper=[...top,'wind-paper','wind-sign','wind-wipe','wind-send','wind-post']
export const moving=[...top,'wind-pause','wind-step']
export const dial=[...top,'wind-left','wind-right','wind-invert']
export async function check(g:Game,shape:Partial<Ink>){
  await expect.poll(()=>read(g),{timeout:55_000}).toMatchObject(shape)
  return read(g)
}
export async function begin(g:Game){
  await g.reaches('home')
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('fix')
  await g.reaches('fix')
  await expect.poll(()=>g.peek()).toMatchObject({ready:true})
  const desk=await g.peek()
  await g.tap('call-mail')
  await g.fits(['back','call-replay','call-wind','call-write'])
  await g.tap('call-wind')
  await g.reaches('windpost')
  await g.fits(paper)
  return desk
}
export function requireCorrection(s:Ink) {
  const matches=Array.from({length:8},(_,i)=>i).filter(i=>s.north.every((v,j)=>v===s.south[(i+j)%8]))
  expect(matches).toHaveLength(1)
  return matches[0]!
}
export async function solve(g:Game){
  const s=await check(g,{phase:'Lock',time:120,shift:0})
  const n=requireCorrection(s)
  for(let i=0;i<Math.min(n,8-n);i++)await g.tap(n>4?'wind-right':'wind-left')
  await check(g,{matches:8,shift:n})
  await g.tap('wind-invert')
  return check(g,{phase:'Result',solved:true,hit:s.ink,blue:s.blue})
}


export async function article(g:Game,browserName:string,key:string){
  const page=g.page
  const back=await g.spot('back')
  const at={id:1,x:back.x+back.w/2,y:back.y+back.h/2}
  if(browserName==='chromium'){
    const c=await page.context().newCDPSession(page)
    try{
      await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[at]})
      await page.waitForTimeout(850)
      await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    }finally{await c.detach()}
  }else{
    await page.mouse.move(at.x,at.y)
    await page.mouse.down()
    await page.waitForTimeout(850)
    await page.mouse.up()
  }
  const handbook=page.locator('dialog.handbook')
  await expect(handbook).toBeVisible()
  await expect(page.frameLocator('dialog.handbook iframe').locator('#'+key+' .path')).toBeInViewport()
  await handbook.locator('button').click()
  await expect(handbook).not.toBeVisible()
}
