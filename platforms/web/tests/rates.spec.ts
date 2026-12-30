import {expect, test} from '@playwright/test'
import {readFile} from 'node:fs/promises'
import {Game} from './game'

interface Meter {
  active:boolean; bad:boolean; confirm:boolean
  seconds:number; pictures:number; p50:number; p5:number; slow:number
  peak:number; gap:number; index:number; frames:number; scene:string; backend:string
}

async function load(g:Game){
  await g.tap('set')
  await g.reaches('settings')
  await g.fits(['back','rates','tier:0','tier:4'])
  await g.tap('rates')
  await g.reaches('rates')
  await g.spot('back')
}
const read=async(g:Game)=>await g.peek() as unknown as Meter
const submitted=async(g:Game)=>(await g.stats()).submitted
const controls=['back','pace-left','pace-right','pace-graph','pace-toggle','pace-stall','pace-csv','pace-clear']
async function record(g:Game){
  await load(g)
  expect(await read(g)).toMatchObject({seconds:0,active:false,bad:false})
  await g.fits(['back','pace-toggle'])
  await g.capture('ready')
  await g.tap('pace-toggle')
  await expect.poll(()=>read(g)).toMatchObject({active:true,seconds:0})
  await g.tap('back')
  await g.reaches('settings')
  await g.settle(1.2)
  await g.tap('rates')
  await g.reaches('rates')
  await g.spot('pace-toggle')
  expect(await read(g)).toMatchObject({active:true,seconds:0})
  await g.tap('back')
  await g.reaches('settings')
  const before=await submitted(g)
  await g.tap('back')
  await g.reaches('home')
  await g.settle(2.65)
  await load(g)
  const end=await submitted(g)
  const reading=await read(g)
  expect(reading.active).toBe(true)
  expect(reading.seconds).toBeGreaterThanOrEqual(2)
  expect(reading.pictures).toBeGreaterThan(0)
  expect(reading.pictures).toBeLessThan(end-before)
  expect(reading.p5).toBeLessThanOrEqual(reading.p50)
  expect(reading.scene).toBe('home')
  expect(reading.backend).toBe((await g.stats()).backend)
  await g.fits(controls)
  return reading
}

test('帧率记录 · 进设置停表，逐秒看真实提交，再回到最长帧 @layout @gpu', async({page,browserName},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const last=await record(g)
  await g.capture('plot')
  const t=await g.spot('pace-graph')
  if(browserName==='chromium'&&info.project.name!=='desktop'){
    await g.drag([t.x+t.w-1,t.y+t.h/2],[t.x+1,t.y+t.h/2])
  }else await page.mouse.click(t.x+1,t.y+t.h/2)
  await expect.poll(()=>read(g)).toMatchObject({index:0})
  await g.tap('pace-right')
  await expect.poll(()=>read(g)).toMatchObject({index:1})
  await g.tap('pace-left')
  await expect.poll(()=>read(g)).toMatchObject({index:0})
  await g.tap('pace-stall')
  await expect.poll(()=>read(g)).toMatchObject({seconds:last.seconds,gap:last.peak,pictures:last.pictures})
  await g.tap('pace-toggle')
  await expect.poll(()=>read(g)).toMatchObject({active:false})
  await g.tap('pace-clear')
  await g.fits(['pace-cancel','pace-erase'])
  await g.tap('pace-cancel')
  await g.spot('pace-clear')
  expect(await read(g)).toMatchObject({confirm:false,pictures:last.pictures})
  await page.keyboard.press('F1')
  const dialog=page.locator('dialog.handbook')
  await expect(page.frameLocator('dialog.handbook iframe').locator('#rates h3')).toBeInViewport()
  await dialog.locator('button').click()
  await expect(dialog).toHaveCount(0)
  expect(await read(g)).toMatchObject({active:false,pictures:last.pictures})
  g.clean()
})

test('帧率记录 · 冷开保留整秒但不自动记录，导出与逐秒核对 @desktop',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  const a=await record(g)
  await page.reload()
  await g.ready()
  await load(g)
  expect(await read(g)).toMatchObject({...a,active:false})
  const pending=page.waitForEvent('download')
  await g.tap('pace-csv')
  const file=await pending
  expect(file.suggestedFilename()).toBe('infinity-fps.csv')
  const path=info.outputPath('submitted.csv')
  await file.saveAs(path)
  const text=await readFile(path,'utf8')
  const [head,...body]=text.trimEnd().split(/\r?\n/)
  expect(head).toBe('active_second,frames,worst_interval_us,over_100ms,same_clock,tier_changes,memory_alerts,last_scene,backend,tier,power,scene_width,scene_height')
  expect(body).toHaveLength(a.seconds)
  const table=body.map(s=>s.split(','))
  for(const [i,row] of table.entries()){
    expect(row).toHaveLength(13)
    expect(Number(row[0])).toBe(i+1)
    expect(row[7]).toBe('home')
    expect(row[8]).toBe(a.backend)
    expect(Number(row[11])).toBeGreaterThan(0)
    expect(Number(row[12])).toBeGreaterThan(0)
  }
  const rates=table.map(r=>Number(r[1])).sort((a,b)=>a-b)
  expect(rates.reduce((p,c)=>p+c,0)).toBe(a.pictures)
  expect(rates[Math.ceil(a.seconds/2)-1]).toBe(a.p50)
  expect(rates[Math.ceil(a.seconds/20)-1]).toBe(a.p5)
  expect(Math.max(...table.map(r=>Number(r[2])))).toBe(a.peak)
  expect(table.reduce((p,r)=>p+Number(r[3]),0)).toBe(a.slow)
  await g.tap('pace-clear')
  await g.tap('pace-erase')
  await expect.poll(()=>read(g)).toMatchObject({active:false,seconds:0})
  await page.reload()
  await g.ready()
  await load(g)
  expect(await read(g)).toMatchObject({active:false,seconds:0,bad:false})
  g.clean()
})

test('帧率记录 · 纸上星海也从画面提交计数，不填满六十帧', async({page},info)=>{
  test.slow()
  const g=new Game(page,info)
  await page.goto('./?gpu=paper')
  await g.ready()
  const a=await record(g)
  expect(a.backend).toBe('Canvas2D')
  await g.capture('paper-rate')
  g.clean()
})
