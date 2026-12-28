import {execFile} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFile,writeFile} from 'node:fs/promises'
import {join} from 'node:path'
import {promisify} from 'node:util'
import {expect,test} from '@playwright/test'
import {Game} from './game'

type Island={
  panel:string; guest:boolean; reply:boolean; phase:number; rocks:number; undo:boolean; solving:boolean
  painting:boolean; sites:number[]|null; readings:(number|null)[]; correct:boolean
}
const state=(g:Game)=>g.peek() as unknown as Promise<Island>
const wait=(g:Game,keys:Partial<Island>)=>expect.poll(()=>state(g),{timeout:65000}).toMatchObject(keys)
const tap=(g:Game,name:string)=>g.tap('reef-'+name)
const fit=(g:Game,names:string[])=>g.fits(names.map(k=>'reef-'+k))
const controls=['back','help','less','phase','more','send']
async function launch(g:Game) {
  await g.tap('braid')
  await g.reaches('braid')
  await g.tap('phase-sea')
  await g.reaches('ripple')
  await g.fits(['wave-back','draw-reef','wave-help'])
  await g.tap('draw-reef')
  await g.reaches('reef')
  await wait(g,{panel:'water',guest:false,solving:false})
}
async function place(g:Game,key:string,x:number,y=0.5){
  const r=await g.spot('reef-'+key)
  const pos=[r.x+x*r.w,r.y+y*r.h] as const
  if(test.info().project.name==='desktop') await g.page.mouse.click(...pos)
  else await g.page.touchscreen.tap(...pos)
}
async function file(g:Game,name:string,size=32){
  await tap(g,'send')
  await wait(g,{panel:'mail'})
  await fit(g,['copy','link','file','back'])
  const arrived=g.page.waitForEvent('download')
  await tap(g,'file')
  const download=await arrived
  expect(download.suggestedFilename()).toBe(name+'.infinity')
  const dest=test.info().outputPath(name+'.infinity')
  await download.saveAs(dest)
  const bytes=await readFile(dest)
  expect(bytes.length).toBe(size)
  expect(bytes.includes(Buffer.from('REEF'))).toBe(true)
  return bytes
}

test('绘海 · 短笔、擦除、撤销和塔位重算 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await launch(g)
  await fit(g,[...controls,'map','undo','clear'])
  await wait(g,{rocks:0,sites:[867,368],phase:0,correct:false})
  await tap(g,'help')
  await wait(g,{panel:'guide'})
  await g.capture('rules')
  await tap(g,'close')
  await place(g,'map',6/48,7/32)
  await wait(g,{rocks:0,undo:false})
  await place(g,'map',23/48,6/32)
  await wait(g,{rocks:1,solving:false,undo:true})
  await g.capture('island')
  await place(g,'map',23/48,6/32)
  await wait(g,{rocks:0,sites:[867,368]})
  await tap(g,'undo')
  await wait(g,{rocks:1})
  await tap(g,'clear')
  await wait(g,{rocks:0,sites:[867,368]})
  await place(g,'phase',9/23)
  await wait(g,{phase:9,correct:true})
  await tap(g,'less')
  await wait(g,{phase:8,correct:false})
  await tap(g,'more')
  await wait(g,{phase:9,correct:true})
  await tap(g,'send')
  await wait(g,{panel:'mail'})
  await fit(g,['copy','link','file','back'])
  await g.capture('post')
  await tap(g,'back')
  await tap(g,'back')
  await g.reaches('ripple')
  g.clean()
})

test('绘海 · 画一道堤，接收题卡并回信，原稿仍在',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await launch(g)
  const r=await g.spot('reef-map')
  if(browserName==='chromium'){
    const pos=(y:number):[number,number]=>[r.x+r.w*23/48,r.y+r.h*y/32]
    await g.drag(pos(6),pos(15),420)
  }else{
    for(const y of [6,9,12,15]) await place(g,'map',23/48,y/32)
  }
  await wait(g,{rocks:4,sites:[862,926],phase:0,correct:false,painting:false})
  await g.capture('breakwater')
  const note=await file(g,'wave-map')
  await tap(g,'back')
  await place(g,'map',5/48,15/32)
  await wait(g,{rocks:5,painting:false})
  await g.open('','#w='+note.toString('base64url'))
  await g.reaches('reef')
  await wait(g,{guest:true,rocks:4,reply:false,correct:false,sites:[862,926],phase:0})
  await fit(g,controls)
  await tap(g,'send')
  await wait(g,{panel:'water',correct:false})
  await place(g,'phase',15/23)
  await wait(g,{phase:15,correct:true})
  await g.capture('solution')
  const answer=await file(g,'wave-answer')
  expect(answer.equals(note)).toBe(false)
  // Keep just one visitor's water history above the author's painting.
  await g.open('','#w='+answer.toString('base64url'))
  await wait(g,{guest:true,rocks:4,phase:15,reply:true,correct:true})
  await tap(g,'finish')
  await wait(g,{guest:false,rocks:5,undo:true})
  // A separate visit must also leave the persisted draft intact.
  await page.goto('about:blank')
  await g.open('','#w='+answer.toString('base64url'))
  await g.reaches('reef')
  await wait(g,{guest:true,rocks:4,phase:15,reply:true,correct:true})
  await g.capture('reply')
  await tap(g,'finish')
  await g.reaches('home')
  await launch(g)
  await wait(g,{guest:false,rocks:5})
  g.clean()
})

// Feed the same Wasm boundary as a burst of move events within one
// animation frame. The game also needs to lift between adjacent taps.
test('绘海 · 同帧转弯、连笔、第二指和封墙拒寄',async({page},info)=>{
  const g=await new Game(page,info).open()
  await launch(g)
  const r=await g.spot('reef-map')
  const burst=(events:number[][])=>page.evaluate(({events,r})=>{
    const {game}=(window as unknown as {infinity:{game:{pointer:(k:number,id:number,x:number,y:number,mouse:boolean,button:number,t:number)=>void}}}).infinity
    for(const [k,id,x,y] of events as [number,number,number,number][]){
      game.pointer(k,id,r.x+r.w*(2+3*x)/48,r.y+r.h*(3+3*y)/32,false,0,performance.now())
    }
  },{events,r})
  // A continuous bent stroke, then an unrelated tap with the same ID.
  await burst([[0,1,7,1],[1,1,7,4],[0,2,2,6],[2,2,3,6],[2,1,10,4],[0,1,13,8],[2,1,13,8]])
  expect(await state(g)).toMatchObject({rocks:8,painting:false,undo:true})
  await tap(g,'undo')
  await wait(g,{rocks:7})
  await tap(g,'undo')
  await wait(g,{rocks:0,undo:false})
  await burst([[0,1,7,0],[1,1,7,9],[3,1,0,0]])
  await wait(g,{rocks:10,painting:false,solving:false,sites:null})
  await tap(g,'send')
  await g.settle(0.2)
  await wait(g,{panel:'water',sites:null,correct:false})
  await g.capture('sealed')
  await tap(g,'undo')
  await wait(g,{rocks:0,sites:[867,368]})
  // The old finger is still down when the viewport rotates.
  await burst([[0,1,7,1],[1,1,7,4]])
  await wait(g,{rocks:4,painting:true})
  await page.setViewportSize({width:844,height:390})
  await wait(g,{rocks:4,painting:false,sites:[862,926]})
  await fit(g,[...controls,'map','undo','clear'])
  await burst([[2,1,15,9]])
  await tap(g,'undo')
  await wait(g,{rocks:0,undo:false,sites:[867,368]})
  g.clean()
})

const desktop=process.env.INFINITY_DESKTOP
if(desktop){
  test('绘海 · 一笔画出无限，原生窗口解题，网页复验回信 @travel',async({page},info)=>{
    test.setTimeout(380_000)
    const g=await new Game(page,info).open()
    await launch(g)
    const r=await g.spot('reef-map')
    const c=await page.context().newCDPSession(page)
    const path=[[2,4],[4,2],[5,2],[9,6],[10,6],[12,4],[10,2],[9,2],[5,6],[4,6],[2,4]] as const
    for(const [i,[col,row]] of path.entries()){
      const x=r.x+r.w*(2+3*col)/48, y=r.y+r.h*(3+3*row)/32
      await c.send('Input.dispatchTouchEvent',{type:i?'touchMove':'touchStart',touchPoints:[{x,y,id:1}]})
    }
    await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
    await c.detach()
    const coast={rocks:19,sites:[1319,192],painting:false}
    await wait(g,{...coast,guest:false,phase:0,undo:true})
    const author=await state(g)
    await g.capture('infinity')
    const bytes=await file(g,'wave-map',41)
    const src=info.outputPath('wave-map.infinity')
    const output=info.outputPath('native')
    await promisify(execFile)('xvfb-run',['-a','-s','-screen 0 1280x800x24','python3','../../tools/reef_check.py',desktop,src,output],{timeout:170_000})
    const record=JSON.parse(await readFile(join(output,'native-reef.json'),'utf8'))
    expect(record.readings[0]).toMatchObject({...coast,guest:true,reply:false,phase:0,readings:author.readings})
    expect(record.readings.at(-1)).toMatchObject({guest:true,correct:true,phase:8,readings:[23,180]})
    const returned=join(output,'wave-answer.infinity')
    const reply=await readFile(returned)
    expect(reply.equals(bytes)).toBe(false)
    await page.goto('about:blank')
    await g.open()
    await g.tap('inbox')
    const choice=page.waitForEvent('filechooser')
    await g.tap('open-file')
    await (await choice).setFiles(returned)
    await g.reaches('reef')
    await wait(g,{...coast,guest:true,reply:true,correct:true,phase:8,readings:[23,180]})
    const verified=await state(g)
    await g.capture('verified')
    await tap(g,'finish')
    await g.reaches('home')
    await launch(g)
    await wait(g,{...coast,guest:false,reply:false,phase:0,readings:author.readings,undo:false})
    const restored=await state(g)
    const sha256=(s:Buffer)=>createHash('sha256').update(s).digest('hex')
    const trace={author,record,verified,restored,code:bytes.toString('base64url'),sha256:sha256(bytes),replySha256:sha256(reply)}
    await writeFile(info.outputPath('reef-trip.json'),JSON.stringify(trace,null,2)+'\n')
    g.clean()
  })
}

// A previously exported chart. The browser must derive the answer again.
test('绘海 · 回收图形上下文后保留来信、试调角度和自己的岛',async({page,browserName},info)=>{
  test.skip(browserName!=='chromium','在 Chromium 上用 WEBGL_lose_context 触发真实的上下文回收')
  test.slow()
  const g=await new Game(page,info).open()
  await launch(g)
  await place(g,'map',23/48,6/32)
  await wait(g,{rocks:1,solving:false})
  await g.open('','#w=4oieVwENnO1eIBYBUkVFRhoBAAAAADAGSAmEEEgJMAYABQEFJwXAAP8')
  await wait(g,{guest:true,reply:false,phase:0,sites:[1319,192]})
  await place(g,'phase',7/23)
  const trial={guest:true,reply:false,rocks:19,correct:false,phase:7,readings:[41,195]}
  await wait(g,trial)
  const next=page.waitForEvent('load')
  await page.evaluate(()=>{
    const ext=document.querySelector<HTMLCanvasElement>('#view')!.getContext('webgl2')!.getExtension('WEBGL_lose_context')
    if(!ext)throw new Error('缺少 WEBGL_lose_context')
    ext.loseContext()
  })
  await next
  await g.ready()
  await g.reaches('reef')
  expect(await state(g)).toMatchObject(trial)
  expect(await page.evaluate(()=>sessionStorage.getItem('losses'))).toBe('1')
  await tap(g,'more')
  await wait(g,{phase:8,correct:true,reply:false,readings:[23,180]})
  await tap(g,'back')
  await g.reaches('home')
  await launch(g)
  await wait(g,{rocks:1,guest:false,undo:false})
  g.clean()
})
