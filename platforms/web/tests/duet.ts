import {expect,test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import type {Game} from './game'

const route = [0,4,8,9,9,25,26,27,31,31,31]
const fork = [0,4,8,9,9,9,25,26,27,31,31]
const top = ['shadow-post','shadow-reset','back','shadow-clock']
const active = [...top,'shadow-undo','shadow-wait','shadow-help',...Array.from({length:32},(_,i)=>'shadow-t'+i)]
const review = [...top,'reply-prev','reply-next','reply-take']

async function at(g:Game, shape:Record<string,unknown>) {
  await expect.poll(()=>g.peek(),{timeout:25_000}).toMatchObject(shape)
}
async function send(g:Game, name:string, canReply:boolean, include:boolean) {
  const before=await g.peek()
  await g.tap('shadow-post')
  await g.reaches('shadowpost')
  await at(g,{canReply,include:false,requested:false})
  await g.fits(['duet-ask','duet-file','duet-copy','duet-share','back',...(canReply?['duet-reply']:[])])
  if(include) {
    await g.tap('duet-reply')
    await at(g,{include:true})
  }
  await g.capture(name)
  const download = g.page.waitForEvent('download')
  await g.tap('duet-file')
  const file=await download
  expect(file.suggestedFilename()).toBe(include?'reply.infinity':'shadow.infinity')
  const path=test.info().outputPath(name+'.infinity')
  await file.saveAs(path)
  const bytes=await readFile(path)
  expect(bytes.toString('utf8',0,4)).toBe('∞W')
  expect(bytes.length).toBeLessThan(640)
  await at(g,{canReply,include,requested:true})
  await g.tap('back')
  await g.reaches('inkshadow')
  await at(g,before)
  return {path,bytes}
}
async function walk(g:Game, path:number[], from=1) {
  for(let i=from;i<path.length;i++) {
    await g.tap(path[i]===path[i-1]?'shadow-wait':'shadow-t'+path[i])
    await at(g,{beat:i,live:path.slice(0,i+1),here:path[i],caught:i===10?2:i>=4?1:0,
      possible:true,solved:i===10})
  }
}

async function atFork(g:Game) {
  // After both letters have arrived, seek into the changed answer.
  // A diamond should be in the corner of the original tile, and
  // nowhere near that corner of the tile on the other sheet.
  await g.tap('shadow-clock')
  await at(g,{beat:5,here:9,shadow:26,friend:25,apart:1,live:fork})
  const spots=[await g.spot('shadow-t25'),await g.spot('shadow-t9')]
  const {submitted,time}=await g.stats()
  await expect.poll(async()=>{
    const s=await g.stats()
    return s.submitted>=submitted+3 && s.time>=time+.35
  },{timeout:45_000}).toBe(true)
  await g.capture('split',async img=>{
    const counts=await g.page.evaluate(async({encoded,spots})=>{
      const image=await createImageBitmap(new Blob([Uint8Array.from(atob(encoded),v=>v.charCodeAt(0))]))
      const canvas=document.createElement('canvas')
      canvas.width=image.width;canvas.height=image.height
      const ctx=canvas.getContext('2d',{willReadFrequently:true})!
      ctx.drawImage(image,0,0)
      image.close()
      const kx=canvas.width/innerWidth,ky=canvas.height/innerHeight
      return spots.map(q=>{
        const cx=(q.x+.77*q.w)*kx,cy=(q.y+.23*q.h)*ky,r=Math.ceil(.17*Math.min(q.w*kx,q.h*ky))
        const pix=ctx.getImageData(Math.floor(cx)-r,Math.floor(cy)-r,2*r+1,2*r+1).data
        let n=0
        for(let j=0;j<pix.length;j+=4){
          const a=pix[j]!,b=pix[j+1]!,c=pix[j+2]!
          if(c>187 && c>a+10 && a>b+8)n++
        }
        return n
      })
    },{encoded:img.toString('base64'),spots})
    expect(counts[0]!).toBeGreaterThan(3)
    expect(counts[1]!).toBe(0)
  })
}

export async function trade(g:Game, red:number[]) {
  const challenge={beat:0,here:0,shadow:0,old:red,stars:[[4,9],[10,31]],caught:0,live:[0],solved:false}
  await g.tap('walk-shadow')
  await g.reaches('inkshadow')
  await at(g,challenge)
  await g.fits(active)
  // Make a losing attempt. It must never leave the sender's device.
  await g.tap('shadow-wait')
  await g.tap('shadow-wait')
  await at(g,{possible:false,here:0,live:[0,0,0]})
  const puzzle = await send(g,'puzzle',false,false)
  await g.open('&reader=B')
  await g.tap('inbox')
  const pick=g.page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await pick).setFiles(puzzle.path)
  await g.reaches('inkshadow')
  await at(g,{...challenge,mail:'challenge'})
  await g.fits(active)
  await walk(g,route)
  const answer=await send(g,'answer',true,true)
  const alone=await send(g,'without-spoiler',true,false)
  expect(puzzle.bytes.equals(alone.bytes)).toBe(true)
  expect(puzzle.bytes.equals(answer.bytes)).toBe(false)

  await g.open('&reader=A','#w='+answer.bytes.toString('base64url'))
  await g.reaches('inkshadow')
  const start={...challenge,mail:'reply',live:route}
  await at(g,start)
  await g.fits(review)
  expect(new URL(g.page.url()).hash).toBe('')
  await g.tap('shadow-clock')
  await at(g,{beat:5,live:route,shadow:26,here:25})
  await g.tap('reply-prev')
  await at(g,{beat:4,here:9,mail:'reply',caught:1})
  await g.capture('meeting')
  await g.tap('reply-take')
  await at(g,{beat:4,mail:'fork',old:red,live:route.slice(0,5)})
  await g.fits(active)
  await walk(g,fork,5)
  await at(g,{friend:31,apart:4})
  const changed=await send(g,'branch',true,true)
  expect(changed.bytes.equals(answer.bytes)).toBe(false)
  await atFork(g)

  // Reading the initial letter again cannot include the new branch.
  await g.tap('shadow-reset')
  await at(g,start)
  for(let i=1;i<=10;i++) {
    await g.tap('reply-next')
    await at(g,{beat:i,live:route,old:red,here:route[i],shadow:red[i],solved:i===10})
  }
  await g.capture('both-lights')
  await g.tap('reply-take')
  await at(g,{...challenge,mail:'fork'})
  await g.open('&reader=B2','#w='+changed.bytes.toString('base64url'))
  await g.reaches('inkshadow')
  await at(g,{...start,live:fork})
  await g.tap('shadow-clock')
  await at(g,{beat:5,live:fork,here:9,shadow:26})
  await g.capture('delayed')
}
