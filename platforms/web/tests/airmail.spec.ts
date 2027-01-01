import {expect,test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'
import {begin,check,paper,read,solve,top} from './letter'

const envelope=['back','ink-copy','ink-share','ink-file']
async function mail(g:Game,name:string){
  await g.tap('wind-post')
  await g.fits(envelope)
  await check(g,{cover:true})
  const choose=g.page.waitForEvent('download')
  await g.tap('ink-file')
  const d=await choose
  expect(d.suggestedFilename()).toBe('ink.infinity')
  const path=test.info().outputPath(name+'.infinity')
  await d.saveAs(path)
  const file=await readFile(path)
  expect(file.toString('utf8',0,4)).toBe('∞W')
  expect(file.length).toBeLessThanOrEqual(568)
  await g.tap('back')
  await check(g,{cover:false})
  return {path,file}
}
async function forbidden(g:Game){
  await g.fits(['back','wind-left','wind-right','wind-invert'])
  const leaks=await g.page.evaluate(()=>['wind-head','wind-reset','wind-add','wind-post','wind-paper','wind-walk']
    .filter(k=>(window as {infinity?:{game:{spot(name:string):unknown}}}).infinity!.game.spot(k)))
  expect(leaks).toEqual([])
}
async function colour(g:Game,key:'together'|'gold'|'blue',r:{x:number,y:number,w:number,h:number}){
  // The view flag can change before WebKit presents it. Wait for new submissions,
  // then sample exactly once. Never retry a frame based on its colours.
  const view={together:0,gold:1,blue:2}[key]
  const state=await read(g)
  expect(state).toMatchObject({phase:'Result',solved:true,view})
  const start=(await g.stats()).submitted
  await expect.poll(async()=>(await g.stats()).submitted,{timeout:45_000}).toBeGreaterThanOrEqual(start+3)
  expect(await read(g)).toEqual(state)
  await g.capture(key,async image=>{
    const sample=await g.page.evaluate(async({r,png})=>{
      const i=await createImageBitmap(new Blob([Uint8Array.from(atob(png),c=>c.charCodeAt(0))]))
      const d=document.createElement('canvas')
      d.width=i.width;d.height=i.height
      const c=d.getContext('2d')!
      c.drawImage(i,0,0)
      const kx=d.width/innerWidth,ky=d.height/innerHeight
      i.close()
      const box=[(r.x+r.w*0.08)*kx,(r.y+r.h*0.15)*ky,r.w*0.84*kx,r.h*0.7*ky] as const
      const b=c.getImageData(...box).data
      let a=0,t=0
      for(let j=0;j<b.length;j+=4){
        const v=b[j]!-b[j+2]!
        if(v>27&&b[j]!>120)a++
        if(v< -27&&b[j+2]!>120)t++
      }
      return {gold:a,blue:t,box:box.map(Math.trunc)}
    },{r,png:image.toString('base64')})
    const end=(await g.stats()).submitted
    console.log('Ink exposure',JSON.stringify({key,view,start,end,...sample}))
    if(key==='blue')expect(sample.gold).toBeLessThan(100)
    else expect(sample.gold).toBeGreaterThan(200)
    if(key==='gold')expect(sample.blue).toBeLessThan(100)
    else expect(sample.blue).toBeGreaterThan(200)
  })
  expect(await read(g)).toEqual(state)
}

test('寄画接笔 · 同一格落两笔，清青与分色都保住金笔 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await begin(g)
  const r=await g.spot('wind-paper')
  const original=await check(g,{ink:1026,blue:0,ready:true})
  await g.tap('wind-send')
  await solve(g)
  await g.fits([...top,'wind-reset','wind-add'])
  await g.tap('wind-add')
  const open=await check(g,{state:original.state,city:'希比港',adding:true,ready:false})
  await g.tap('wind-send')
  expect(await read(g)).toEqual(open)
  await g.tap('wind-sign')
  const doubled=await check(g,{ink:2052,blue:1026,ready:true})
  await g.tap('wind-wipe')
  expect(await read(g)).toEqual(open)
  await g.tap('wind-sign')
  expect(await read(g)).toEqual(doubled)
  await g.tap('wind-post')
  await g.fits(envelope)
  await g.capture('envelope')
  await g.tap('back')
  await g.tap('wind-send')
  const flow=await check(g,{phase:'Lock',ink:2052})
  expect(flow.dye).not.toBe(doubled.dye)
  await g.capture('meeting')
  const result=await solve(g)
  expect(result).toMatchObject({state:doubled.state,dye:doubled.dye,shift:2,view:0,hit:2052})
  await g.fits([...top,'wind-post','wind-reset','wind-walk'])
  await colour(g,'together',r)
  await g.tap('wind-head')
  expect(await check(g,{view:1})).toEqual({...result,view:1})
  await colour(g,'gold',r)
  await g.tap('wind-head')
  expect(await check(g,{view:2})).toEqual({...result,view:2})
  await colour(g,'blue',r)
  await g.tap('wind-head')
  expect(await check(g,{view:0})).toEqual(result)
  g.clean()
})

test('寄画接笔 · 画信文件进来，贴回的画码可复原两层',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await begin(g)
  const first=await read(g)
  const one=await mail(g,'first')
  await g.open('&visitor=2')
  await g.tap('inbox')
  const choose=page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await choose).setFiles(one.path)
  await g.reaches('windpost')
  const mask=await check(g,{phase:'Lock',received:true,blue:0,ink:1026})
  await forbidden(g)
  await g.tap('wind-invert')
  await check(g,{phase:'Result',solved:false,received:true})
  await g.tap('wind-retry')
  expect(await check(g,{phase:'Lock',trials:1})).toEqual({...mask,trials:1})
  await forbidden(g)
  const gold=await solve(g)
  expect(gold.state).toBe(first.state)
  await g.tap('wind-add')
  await g.fits(paper)
  await g.tap('wind-paper')
  const drawing=await check(g,{adding:true,ink:1053,blue:27,side:1})
  const two=await mail(g,'second')
  expect(one.file.equals(two.file)).toBe(false)
  await g.open('&visitor=1','#w='+two.file.toString('base64url'))
  await g.reaches('windpost')
  await check(g,{phase:'Lock',received:true,blue:27,ink:1053})
  await forbidden(g)
  expect(await solve(g)).toMatchObject({state:drawing.state,dye:drawing.dye,ink:1053,hit:1053})
  await g.tap('wind-head')
  await g.tap('wind-head')
  await check(g,{view:2})
  await g.capture('last-stroke')
  const three=await mail(g,'third')
  expect(three.file.equals(two.file)).toBe(true)
  await g.tap('back')
  await g.reaches('home')
  g.clean()
})
