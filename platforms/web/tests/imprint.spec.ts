import {expect,test} from '@playwright/test'
import {readFile,writeFile} from 'node:fs/promises'
import {execFile} from 'node:child_process'
import {createHash} from 'node:crypto'
import {join} from 'node:path'
import {promisify} from 'node:util'
import {Game} from './game'

type State={
  mode:'puzzle'|'design'|'guest'; view:string; index:number; count:number; focus:number
  degrees:number[]; dials:number; stone:string; angles:number[]; gaps:number[]; exact:boolean
  faces:number[]; notice:string
}
const state=async(g:Game)=>await g.peek() as unknown as State
const layers=['cast-layer:0','cast-layer:1','cast-layer:2']
const common=['back','cast-help','cast-view','cast-reset','cast-check',...layers]
const dials=(n:number)=>Array.from({length:n},(_,i)=>['cast-down:'+i,'cast-turn:'+i,'cast-up:'+i]).flat()
const puzzles=['cast-next','cast-hint','cast-design']

async function enter(g:Game){
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.fits(['enter','maze','imprint','umbra','beacon','loom'])
  await g.tap('imprint')
  await g.reaches('imprint')
  await g.settle(0.4)
}
async function turn(g:Game,i:number,by:number){
  const pose=(await state(g)).degrees
  for(let n=0;n<Math.abs(by);n++){
    await g.tap((by>0?'cast-up:':'cast-down:')+i)
    pose[i]!+=Math.sign(by)*15
    await expect.poll(async()=>(await state(g)).degrees).toEqual(pose)
  }
}

test('四维拓印 · 中层一样的两面要靠另外两刀判别 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.fits([...common,...dials(1),...puzzles])
  const start=await state(g)
  expect(start).toMatchObject({degrees:[-30,0,0],index:0,count:0,exact:false,focus:1,dials:1,mode:'puzzle'})
  expect(start.gaps[1]).toBeLessThan(1e-5)
  expect(start.gaps[0]).toBeCloseTo(0.041539885618,9)
  expect(start.gaps[2]).toBeCloseTo(0.103316364421,9)
  await g.capture('middle')
  await g.tap('cast-help')
  await g.spot('cast-close')
  await g.capture('instructions')
  await g.tap('cast-close')
  await expect.poll(async()=>(await state(g)).view).toBe('Desk')
  await g.tap('cast-check')
  await expect.poll(()=>state(g)).toMatchObject({count:0,focus:start.gaps.indexOf(Math.max(...start.gaps))})
  await g.capture('overhang')
  await g.tap('cast-hint')
  await expect.poll(async()=>(await state(g)).notice).toContain('XW')
  await turn(g,0,4)
  expect((await state(g)).exact).toBe(true)
  await g.tap('cast-check')
  await expect.poll(()=>state(g)).toMatchObject({view:'Success',count:1})
  await g.fits(['cast-close','cast-next'])
  await g.capture('collected')
  await g.tap('cast-next')
  await expect.poll(()=>state(g)).toMatchObject({view:'Desk',dials:2,index:1})
  // 'Next' moves from the celebration sheet to the bottom of the desk.
  // The input event precedes drawing that new set of controls by a frame.
  await g.fits([...common,...dials(2),...puzzles])
  await g.tap('cast-next')
  await expect.poll(()=>state(g)).toMatchObject({view:'Desk',dials:3,index:2})
  await g.fits([...common,...dials(3),...puzzles])
  await g.tap('cast-layer:0')
  await expect.poll(async()=>(await state(g)).focus).toBe(0)
  await g.capture('simplex')
  g.clean()
})

test('四维拓印 · 寄出三层印模，来信能独立求解并且不替换印册 @expedition',async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await turn(g,0,1)
  const own=await state(g)
  await g.tap('cast-design')
  await g.fits([...common,...dials(3),'cast-next'])
  const first=await state(g)
  if(browserName==='chromium'){
    const box=await g.spot('cast-view')
    await g.drag([box.x+box.w*0.4,box.y+box.h*0.5],[box.x+box.w*0.62,box.y+box.h*0.35],200)
    await expect.poll(async()=>(await state(g)).angles).not.toEqual(first.angles)
    expect((await state(g)).degrees).toEqual(first.degrees)
    const d=await g.spot('cast-turn:0')
    await g.drag([d.x+d.w*0.6,d.y+d.h/2],[d.x+d.w*0.24,d.y+d.h/2],220)
    await expect.poll(async()=>(await state(g)).degrees[0]!).toBeLessThan(0)
  }
  await g.tap('cast-reset')
  await expect.poll(async()=>(await state(g)).degrees).toEqual([0,0,0])
  await g.tap('cast-next')
  await expect.poll(()=>state(g)).toMatchObject({stone:'正十六胞体',mode:'design'})
  await turn(g,0,2)
  await turn(g,1,-1)
  await turn(g,2,1)
  const art=await state(g)
  await g.capture('design')
  await g.tap('cast-check')
  await g.fits(['cast-file','cast-copy','cast-share','cast-close'])
  await g.capture('post')
  const file=info.outputPath('impressions.infinity')
  const next=page.waitForEvent('download')
  await g.tap('cast-file')
  const letter=await next
  expect(letter.suggestedFilename()).toBe('impressions.infinity')
  await letter.saveAs(file)
  const bytes=await readFile(file)
  expect(bytes.length).toBeLessThan(116)
  expect(bytes.includes(Buffer.from('CAST'))).toBe(true)
  expect(bytes.includes(Buffer.from('TURN'))).toBe(false)
  if(browserName==='chromium'){
    await page.context().grantPermissions(['clipboard-read','clipboard-write'])
    await g.tap('cast-copy')
    await expect.poll(()=>page.evaluate(()=>navigator.clipboard.readText())).toBe(bytes.toString('base64url'))
  }
  await g.open()
  await g.tap('inbox')
  const wait=page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await wait).setFiles(file)
  await g.reaches('imprint')
  await g.fits([...common,...dials(3),'cast-hint'])
  const guest=await state(g)
  expect(guest).toMatchObject({mode:'guest',degrees:[0,0,0],exact:false,stone:art.stone})
  await g.capture('guest')
  await turn(g,0,2)
  await turn(g,1,-1)
  await turn(g,2,1)
  expect(await state(g)).toMatchObject({exact:true,faces:art.faces,degrees:art.degrees})
  await g.tap('cast-check')
  await expect.poll(()=>state(g)).toMatchObject({view:'Success',count:0})
  await g.fits(['cast-next','cast-close','cast-forward'])
  await g.tap('cast-forward')
  await expect.poll(()=>state(g)).toMatchObject({view:'Export'})
  const again=page.waitForEvent('download')
  await g.tap('cast-file')
  const forwarded=info.outputPath('forward.infinity')
  await (await again).saveAs(forwarded)
  expect(await readFile(forwarded)).toEqual(bytes)
  await g.tap('cast-close')
  await expect.poll(()=>state(g)).toMatchObject({view:'Success',count:0})
  await g.tap('cast-next')
  await g.reaches('home')
  await enter(g)
  expect(await state(g)).toMatchObject({mode:'puzzle',index:own.index,degrees:own.degrees,count:own.count})
  await g.tap('cast-design')
  await expect.poll(()=>state(g)).toMatchObject({mode:'design',degrees:art.degrees,stone:art.stone})
  await g.open('','#w='+bytes.toString('base64url'))
  await g.reaches('imprint')
  // A hash-only visit stays on the same canvas. Wait for Rust to consume
  // the new letter, even when the previous screen was already 'imprint'.
  await expect.poll(()=>state(g)).toMatchObject({mode:'guest',degrees:[0,0,0],gaps:guest.gaps})
  g.clean()
})

const desktop=process.env.INFINITY_DESKTOP
if(desktop){
  test('网页留印，原生三轴逐次求解，网页收回原题 @travel',async({page},info)=>{
    test.setTimeout(420_000)
    const g=await new Game(page,info).open()
    await enter(g)
    await g.tap('cast-design')
    await g.tap('cast-next')
    await expect.poll(()=>state(g)).toMatchObject({mode:'design',stone:'正十六胞体'})
    await g.tap('cast-reset')
    await expect.poll(async()=>(await state(g)).degrees).toEqual([0,0,0])
    await turn(g,0,2)
    await turn(g,1,-1)
    await turn(g,2,1)
    const web=await state(g)
    expect(web.degrees).toEqual([30,-15,15])
    await g.capture('outgoing')
    await g.tap('cast-check')
    const file=info.outputPath('impressions.infinity')
    const next=page.waitForEvent('download')
    await g.tap('cast-file')
    await (await next).saveAs(file)
    const bytes=await readFile(file)
    expect(bytes.length).toBe(97)
    const output=info.outputPath('native')
    await promisify(execFile)('xvfb-run',['-a','-s','-screen 0 1280x800x24','python3','../../tools/imprint_check.py',desktop,file,output],{timeout:206_000})
    const record=JSON.parse(await readFile(join(output,'native-imprint.json'),'utf8'))
    expect(record.won).toMatchObject({mode:'guest',exact:true,count:0,faces:web.faces,degrees:web.degrees})
    const incoming=join(output,'impressions.infinity')
    expect(await readFile(incoming)).toEqual(bytes)
    await g.open()
    await g.tap('inbox')
    const wait=page.waitForEvent('filechooser')
    await g.tap('open-file')
    await (await wait).setFiles(incoming)
    await g.reaches('imprint')
    const returned=await state(g)
    expect(returned).toMatchObject({mode:'guest',degrees:[0,0,0],count:0,exact:false,stone:web.stone})
    expect(returned.faces).toEqual(record.history[0].faces)
    const replay=[returned]
    for(const [axis,button] of ['cast-up:0','cast-up:0','cast-down:1','cast-up:2'].entries()){
      await g.tap(button)
      const target=record.history[axis+1]
      await expect.poll(async()=>(await state(g)).degrees).toEqual(target.degrees)
      const now=await state(g)
      replay.push(now)
      expect(now.faces).toEqual(target.faces)
      expect(now.exact).toBe(target.exact)
      for(const [i,gap] of now.gaps.entries())expect(gap).toBeCloseTo(target.gaps[i],9)
    }
    const solved=await state(g)
    await g.capture('return')
    const sha256=createHash('sha256').update(bytes).digest('hex')
    await writeFile(info.outputPath('imprint-trip.json'),JSON.stringify({web,record,replay,solved,sha256},null,2)+'\n')
    g.clean()
  })
}
