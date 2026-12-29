import {execFile} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFile,writeFile} from 'node:fs/promises'
import {join} from 'node:path'
import {promisify} from 'node:util'
import {expect,test} from '@playwright/test'
import {Game} from './game'

type Mail={
  mail:true; guest:boolean; received:boolean; test:boolean; select:boolean; sealed:boolean
  source:number[]; lost:number; steps:number[]; count:number; port:number; cuts:number
  spin:number[]; raw:number[]; power:number[]; solved:boolean; kept:boolean; hint:boolean
  routes:number; next:number; warning:boolean; trial:number; trialPower:number[]
  outbox:boolean; help:boolean
}
const view=(g:Game)=>g.peek() as unknown as Promise<Mail>
const check=(g:Game,s:Partial<Mail>)=>expect.poll(()=>view(g)).toMatchObject(s)
const series=(key:string,n:number)=>Array.from({length:n},(_,i)=>key+':'+i)
const fields=['orbit-back','orbit-help',...series('orbit-mode',4),...series('port',24),'orbit-undo','orbit-reset']
const seal=[...series('post-cut',5),'post-test','post-send']
const buttons=['post-close','post-copy','post-link','post-file']
const source=[1,3,4,16,21,0], detour=[21,9,8,22,1,0], opposite=[1,22,8,9,21,0]
const signature=[0,-24,-6,-48]
async function start(g:Game) {
  await g.tap('armillary')
  await g.reaches('armillary')
  await g.tap('orbit-mode:3')
  await check(g,{mail:true,guest:false})
}
async function sail(g:Game,steps:number[]) {
  for(const [i,k] of steps.entries()){
    await g.tap('port:'+k)
    await check(g,{count:i+1,port:k})
  }
}
async function send(g:Game,reply:boolean) {
  await g.tap('post-send')
  await check(g,{outbox:true})
  const download=g.page.waitForEvent('download')
  await g.tap('post-file')
  const file=await download
  expect(file.suggestedFilename()).toBe(reply?'detour-reply.infinity':'detour.infinity')
  const path=test.info().outputPath(file.suggestedFilename())
  await file.saveAs(path)
  const bytes=await readFile(path)
  expect(bytes.length).toBeLessThanOrEqual(32)
  await g.tap('post-close')
  return bytes
}

test('断星来信 · 两次归来三轴相同，只有一次全亮 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await start(g)
  await g.fits([...fields,'post-example','post-import'])
  await g.tap('orbit-help')
  await check(g,{help:true})
  await g.capture('detour-help')
  await g.tap('orbit-close')
  await g.tap('post-example')
  await check(g,{source,select:true,lost:3,spin:signature})
  const frame=(await view(g)).raw
  await g.fits([...fields,...seal])
  await g.capture('detour-closed')
  await g.tap('post-test')
  await check(g,{steps:[],source,test:true,solved:false})
  await g.tap('port:1')
  await g.tap('port:3')
  await check(g,{warning:true,steps:[1]})
  await g.tap('orbit-undo')
  await sail(g,opposite)
  await check(g,{solved:false,kept:false,raw:frame,spin:[0,24,6,48],power:[0,1]})
  await g.fits([...fields,'post-edit','orbit-retry'])
  await g.settle()
  await g.capture('detour-dark')
  await g.tap('orbit-retry')
  await check(g,{hint:true,routes:1,next:1<<21,steps:[]})
  await g.capture('detour-hint')
  await sail(g,detour)
  await check(g,{solved:true,kept:true,raw:frame,spin:signature,power:[1,0]})
  await g.fits([...fields,'post-edit','post-send'])
  await g.settle()
  await g.capture('detour-gold')
  await g.tap('post-send')
  await g.fits(buttons)
  await check(g,{outbox:true})
  await g.capture('detour-envelope')
  await g.tap('post-close')
  await g.tap('orbit-undo')
  await g.fits([...fields,'orbit-recall','orbit-hint','post-edit'])
  await check(g,{solved:false,kept:true,count:5})
  await g.tap('orbit-recall')
  await check(g,{steps:detour,solved:true})
  g.clean()
})

test('断星来信 · 原题与回信过境，自己的草稿仍在',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await start(g)
  await sail(g,source)
  await g.tap('post-cut:1')
  await check(g,{source,lost:3,select:true})
  const letter=await send(g,false)
  await g.tap('orbit-reset')
  await sail(g,[1,2,14])
  await g.tap('orbit-back')
  await g.reaches('home')
  await g.open('','#w='+letter.toString('base64url'))
  await g.reaches('armillary')
  await check(g,{guest:true,received:false,source,lost:3,steps:[],test:true,kept:false})
  await sail(g,detour)
  await check(g,{solved:true,power:[1,0]})
  const response=await send(g,true)
  expect(response.equals(letter)).toBe(false)
  await g.tap('orbit-back')
  await g.reaches('home')
  await start(g)
  await check(g,{steps:[1,2,14],sealed:false,test:false})
  await g.tap('orbit-back')
  await g.reaches('home')
  await g.tap('inbox')
  const choice=page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await choice).setFiles(test.info().outputPath('detour-reply.infinity'))
  await g.reaches('armillary')
  await check(g,{guest:true,received:true,steps:detour,solved:true,source,lost:3,spin:signature,power:[1,0]})
  await g.capture('detour-received')
  await g.tap('orbit-reset')
  await check(g,{received:true,steps:[],solved:false})
  await g.tap('post-original')
  await check(g,{received:true,steps:detour,solved:true})
  await g.tap('orbit-back')
  await g.reaches('home')
  await start(g)
  await check(g,{steps:[1,2,14],sealed:false})
  g.clean()
})

test('断星来信 · 拒绝无解断点，改题不会改写干涉仪 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await start(g)
  await g.tap('post-import')
  await check(g,{sealed:false,warning:true})
  await g.tap('orbit-mode:2')
  await g.tap('beam-stage:4')
  const ring=[1,2,14,12,10,0]
  await sail(g,ring)
  await g.tap('orbit-mode:3')
  await g.tap('post-import')
  await check(g,{source:ring,select:true})
  const first=await view(g)
  expect(first.cuts&(1<<2)).toBe(0)
  await g.tap('post-cut:1')
  await check(g,{lost:first.lost,warning:true})
  for(const [i,k] of ring.slice(0,5).entries()){
    if((first.cuts&(1<<k)) && k!==first.lost){
      await g.tap('post-cut:'+i)
      await check(g,{lost:k,warning:false})
      break
    }
  }
  await g.tap('post-test')
  await g.tap('orbit-hint')
  await check(g,{hint:true})
  expect((await view(g)).routes).toBeGreaterThan(0)
  await g.tap('post-edit')
  await g.tap('orbit-undo')
  await check(g,{sealed:false,steps:ring.slice(0,5)})
  await g.tap('orbit-mode:2')
  await expect.poll(()=>g.peek()).toMatchObject({light:true,steps:ring})
  g.clean()
})

const desktop=process.env.INFINITY_DESKTOP
if(desktop){
  test('断星来信 · 在原生窗口绕行，回到网页核对两封信 @travel',async({page},info)=>{
    test.setTimeout(260_000)
    const g=await new Game(page,info).open()
    await start(g)
    await sail(g,source)
    await g.tap('post-cut:1')
    await check(g,{source,lost:3,select:true})
    const author=await view(g)
    const letter=await send(g,false)
    await g.tap('orbit-back')
    await g.reaches('home')
    // End the sending renderer. It cannot solve the route for the native process.
    await page.goto('about:blank')
    const out=info.outputPath('linux')
    await promisify(execFile)('xvfb-run',['-a','-s','-screen 0 1280x800x24','python3',
      '../../tools/letter_check.py',desktop,info.outputPath('detour.infinity'),out],{timeout:145_000})
    const record=JSON.parse(await readFile(join(out,'native-letter.json'),'utf8'))
    expect(record.readings[0]).toMatchObject({guest:true,source,lost:3,steps:[],hint:false})
    expect(record.readings[6]).toMatchObject({steps:detour,solved:true,power:[1,0],spin:signature})
    const reply=await readFile(join(out,'detour-reply.infinity'))
    expect(reply.equals(letter)).toBe(false)
    await g.open('','#w='+reply.toString('base64url'))
    await g.reaches('armillary')
    await check(g,{guest:true,received:true,steps:detour,solved:true,source,lost:3,spin:signature,power:[1,0]})
    const verified=await view(g)
    await g.capture('detour-returned')
    await g.tap('orbit-back')
    await g.reaches('home')
    await start(g)
    const restored=await view(g)
    expect(restored).toEqual(author)
    const sha=(data:Buffer)=>createHash('sha256').update(data).digest('hex')
    const trace={author,record,verified,restored,code:letter.toString('base64url'),
      reply:reply.toString('base64url'),sha256:sha(letter),replySha256:sha(reply)}
    await writeFile(info.outputPath('letter-trip.json'),JSON.stringify(trace,null,2)+'\n')
    g.clean()
  })
}
