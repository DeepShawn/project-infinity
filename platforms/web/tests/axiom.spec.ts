import {readFile} from 'node:fs/promises'
import {expect, test} from '@playwright/test'
import {Game} from './game'

type Proof = {
  mode:'lesson'|'author'|'guest'; lesson:number; view:string; point:number; g:number; speed:number
  tick:number; at:number; facts:number[]|null; holds:boolean|null; map:boolean; tested:number
  false:number; scanning:boolean; done:number; witness:number; law:string; notice:string
}
const state = (g:Game) => g.peek() as unknown as Promise<Proof>
const wait = (g:Game,s:Partial<Proof>) => expect.poll(()=>state(g),{timeout:45_000}).toMatchObject(s)
const hit = (g:Game,k:string) => g.tap('proof-'+k)
const fit = (g:Game,names:string[]) => g.fits(names.map(n=>'proof-'+n))
const controls = ['back','help','trace','minus:0','value:0','plus:0','minus:1','value:1','plus:1','map','open','mode']
async function desk(g:Game) {
  await g.open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('axiom')
  await g.reaches('axiom')
  await wait(g,{view:'Desk',point:24,mode:'lesson',lesson:0,done:0,tick:240,holds:true,tested:1})
}
async function cell(g:Game,k:number,desktop=false) {
  if(!(await state(g)).map) await hit(g,'map')
  const r=await g.spot('proof-grid')
  const x=r.x+r.w*((k%7)+0.5)/7
  const y=r.y+r.h*(6.5-Math.floor(k/7))/7
  if(desktop) await g.page.mouse.click(x,y)
  else await g.page.touchscreen.tap(x,y)
  await wait(g,{map:true,point:k,tick:240})
}
async function letter(g:Game,path:string,filename:string,length:number) {
  await fit(g,['file','copy','link','close'])
  const download=g.page.waitForEvent('download')
  await hit(g,'file')
  const file=await download
  expect(file.suggestedFilename()).toBe(filename)
  await file.saveAs(path)
  const bytes=await readFile(path)
  expect(bytes.length).toBe(length)
  expect(bytes.includes(Buffer.from('AXIO'))).toBe(true)
  return bytes
}

test('世界校样 · 只移动初值，找到反例，再把那一刻交给沙盒 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=new Game(page,info)
  await desk(g)
  await fit(g,[...controls,'hint','verify'])
  await g.capture('observatory')
  const start=await state(g)
  expect(start.facts).toEqual([1081,691,1014,3])
  await hit(g,'trace')
  await expect.poll(async()=>Math.abs((await state(g)).at-120)).toBeLessThan(3)
  await g.capture('recording')
  await hit(g,'run')
  await hit(g,'help')
  await wait(g,{view:'Help'})
  await g.capture('notes')
  await hit(g,'close')
  await hit(g,'verify')
  await wait(g,{view:'Desk',done:0,holds:true})
  for(const k of [23,22,21]){
    await hit(g,'minus:0')
    await wait(g,{point:k})
  }
  await wait(g,{point:21,g:88,speed:100,tick:240,holds:false,facts:[1383,435,1030,3]})
  await g.capture('disproof')
  await hit(g,'verify')
  await wait(g,{view:'Result',done:1})
  await fit(g,['reply','open','next','close'])
  await g.capture('judgement')
  await hit(g,'open')
  await g.reaches('sandbox')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',lever:0,bodies:3})
  await g.settle()
  expect((await g.peek()).tick).toBe(4)
  const area=page.viewportSize()!
  if(area.height/area.width>=1.9){
    // Just as in a new sandbox, fit the orbit between the two margins.
    expect(Number((await g.peek()).lg)).toBeGreaterThan(Math.log10(3.8))
  }
  await g.capture('initial')
  await g.tap('back')
  await g.reaches('axiom')
  await wait(g,{view:'Result',point:21,done:1})
  await hit(g,'next')
  await wait(g,{view:'Desk',lesson:1,point:24})
  await cell(g,6,info.project.name==='desktop')
  expect((await state(g)).facts![3]).toBeLessThan(3)
  await hit(g,'verify')
  await wait(g,{view:'Result',done:2})
  await hit(g,'next')
  await wait(g,{view:'Desk',lesson:2})
  await cell(g,43,info.project.name==='desktop')
  await wait(g,{holds:false,facts:[1573,553,1261,3]})
  await g.capture('returning')
  await hit(g,'verify')
  await wait(g,{view:'Result',done:3})
  g.clean()
})

test('猜想与回信 · 一封信只寄出两条判据，收信人重演并找出可复验的初值',async({page},info)=>{
  test.slow()
  const g=new Game(page,info)
  await desk(g)
  await hit(g,'mode')
  await wait(g,{mode:'author',tick:240,holds:true})
  await fit(g,[...controls,'scan','edit','mail'])
  await hit(g,'edit')
  await hit(g,'join')
  const fields=['0','1'].flatMap(i=>['metric','compare','less','more'].map(s=>s+':'+i))
  await fit(g,[...fields,'join','apply','close'])
  await hit(g,'less:0')
  await g.capture('compose')
  await hit(g,'apply')
  await wait(g,{view:'Desk',mode:'author',tested:1})
  const {law}=await state(g)
  expect(law).toContain('且')
  expect(law).toContain('1250')
  await hit(g,'mail')
  const note=await letter(g,info.outputPath('conjecture.infinity'),'conjecture.infinity',24)
  await g.open('','#w='+note.toString('base64url'))
  await g.reaches('axiom')
  await wait(g,{mode:'guest',point:24,law,witness:-1,holds:true,tick:240})
  await hit(g,'scan')
  await wait(g,{scanning:true,map:true})
  await expect.poll(async()=>(await state(g)).tested,{timeout:140_000}).toBe(49)
  const surveyed=await state(g)
  expect(surveyed.false).toBeGreaterThan(10)
  expect(surveyed.scanning).toBe(false)
  await g.capture('atlas')
  await hit(g,'scan')
  await wait(g,{holds:false,tick:240})
  const {point,facts}=await state(g)
  await hit(g,'verify')
  await wait(g,{view:'Result',done:0})
  await hit(g,'reply')
  const answer=await letter(g,info.outputPath('counterexample.infinity'),'counterexample.infinity',24)
  expect(answer.equals(note)).toBe(false)
  await g.open('','#w='+answer.toString('base64url'))
  await g.reaches('axiom')
  await wait(g,{mode:'guest',witness:point,point,facts,law,holds:false,tick:240,tested:1,done:0})
  await g.capture('replication')
  g.clean()
})
