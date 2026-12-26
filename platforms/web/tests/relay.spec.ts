import { expect, test, type TestInfo } from '@playwright/test'
import { readFile,writeFile } from 'node:fs/promises'
import { execFile } from 'node:child_process'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { Game } from './game'

async function enter(g: Game) {
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async () => Number((await g.peek()).tick)).toBeGreaterThan(30)
}

async function download(g: Game, info: TestInfo, key: string, name: string) {
  const waiting = g.page.waitForEvent('download')
  await g.tap(key)
  const file = await waiting
  expect(file.suggestedFilename()).toBe('infinity-' + name + '.infinity')
  const path = info.outputPath(name + '.infinity')
  await file.saveAs(path)
  return path
}

async function deliver(g: Game, path: string, target: string) {
  await g.tap('inbox')
  const choosing = g.page.waitForEvent('filechooser')
  await g.tap('open-file')
  await (await choosing).setFiles(path)
  await g.reaches(target)
}

async function fits(g:Game, fields: string[]) {
  const v = g.page.viewportSize()!
  const previous: { name: string, x: number,y: number,w: number,h: number }[] = []
  for (const name of fields) {
    const r = await g.spot(name)
    expect(r.x, name).toBeGreaterThanOrEqual(-1)
    expect(r.y, name).toBeGreaterThanOrEqual(-1)
    expect(r.x+r.w, name).toBeLessThanOrEqual(v.width+1)
    expect(r.y+r.h, name).toBeLessThanOrEqual(v.height+1)
    expect(r.h, name).toBeGreaterThanOrEqual(32)
    for (const b of previous) {
      const dx = Math.min(r.x+r.w, b.x+b.w)-Math.max(r.x,b.x)
      const dy = Math.min(r.y+r.h, b.y+b.h)-Math.max(r.y,b.y)
      expect(Math.min(dx,dy),name+' / '+b.name).toBeLessThan(1)
    }
    previous.push({name,...r})
  }
}

test('接力菜单、回放刻度与横竖屏 @layout',async ({page}, info) => {
  test.slow()
  const g = await new Game(page,info).open()
  await enter(g)
  await g.tap('pause')
  await g.spot('relay')
  const frozen = await g.peek()
  expect(frozen.paused).toBe(true)
  const sizes = [page.viewportSize()!]
  if (info.project.name === 'phone-webgl') sizes.push({width:568,height:320},{width:390,height:390},{width:300,height:540})
  for(const v of sizes) {
    await page.setViewportSize(v)
    await fits(g,['m0','m1','m2','relay','m4'])
    await page.screenshot({path:info.outputPath('pause-'+v.width+'.png')})
  }
  await g.tap('relay')
  await g.reaches('relay')
  for(const v of sizes.reverse()) {
    await page.setViewportSize(v)
    await fits(g,['back','export-reel','step-back','step-next','scrub','replay','rate','relay-end','take'])
    const shot=await page.screenshot({path:info.outputPath('relay-'+v.width+'.png')})
    // A touch target can still be registered if its ink was accidentally
    // queued after the render pass. Check the actual play sign and its bezel.
    const region=await g.spot('replay')
    const visible=await page.evaluate(async ({region,bytes,v})=>{
      const image=await createImageBitmap(new Blob([Uint8Array.from(atob(bytes),c=>c.charCodeAt(0))]))
      const canvas=document.createElement('canvas')
      canvas.width=48
      canvas.height=48
      const c=canvas.getContext('2d')!
      const k=image.width/v.width
      c.drawImage(image,region.x*k,region.y*k,region.w*k,region.h*k,0,0,48,48)
      image.close()
      const d=c.getImageData(0,0,48,48).data
      let light=0, dark=0
      for(let i=0;i<d.length;i+=4) {
        const sum=d[i]!+d[i+1]!+d[i+2]!
        if(sum<140) dark++
        if(sum>450) light++
      }
      return {light,dark}
    },{region,bytes:shot.toString('base64'),v})
    expect(visible.light).toBeGreaterThan(20)
    expect(visible.dark).toBeGreaterThan(700)
  }
  await g.tap('relay-end')
  await expect.poll(() => g.peek()).toMatchObject({ verified:true,tick:frozen.tick,hash:frozen.hash })
  await g.tap('back')
  await g.reaches('chamber')
  expect(await g.peek()).toMatchObject({paused:true, tick:frozen.tick, hash:frozen.hash})
  g.clean()
})

test('接力文件重演真实操作，任意拍接手再寄出 @gpu', async ({page,browserName},info) => {
  test.slow()
  const g = await new Game(page,info).open()
  await enter(g)
  const {width:w,height:h}=page.viewportSize()!
  if(browserName==='chromium') {
    await g.drag([w*0.22,h*0.73],[w*0.22,h*0.63],700)
    await g.drag([w*0.75,h*0.5],[w*0.49,h*0.5])
  } else {
    await page.keyboard.down('d')
    await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(80)
    await page.keyboard.up('d')
  }
  await g.tap('pause')
  await g.spot('relay')
  const end=await g.peek()
  await g.tap('relay')
  await g.reaches('relay')
  const file=await download(g,info,'export-reel','relay')
  expect((await readFile(file)).subarray(0,4).toString()).toBe('∞R')
  await g.open()
  await deliver(g,file,'relay')
  const first=await g.peek()
  expect(first).toMatchObject({played:0,ticks:end.tick,verified:false,failed:false,resume:false})
  if(browserName==='chromium') {
    await g.drag([w*0.7,h*0.45],[w*0.36,h*0.42])
    await g.spread([w*0.5,h*0.43],50,100)
    await expect.poll(async()=>Number((await g.peek()).zoom)).toBeLessThan(0.88)
    expect((await g.peek()).hash).toBe(first.hash)
    await page.screenshot({path:info.outputPath('observer.png')})
    await g.tap('recenter')
    await expect.poll(() => g.peek()).toMatchObject({zoom:1,yaw:0})
  }
  await g.tap('rate')
  await g.tap('replay')
  await expect.poll(() => g.peek()).toMatchObject({verified:true,tick:end.tick,hash:end.hash,rate:2,running:false})
  await page.screenshot({path:info.outputPath('matched.png')})
  await g.tap('scrub')
  await expect.poll(async()=>Number((await g.peek()).played)).toBeLessThan(Number(end.tick)*0.58)
  await expect.poll(() => g.peek()).toMatchObject({ready:true,verified:false,seeking:false})
  const mid=await g.peek()
  expect(Number(mid.played)).toBeGreaterThan(Number(end.tick)*0.42)
  await g.tap('step-back')
  await expect.poll(() => g.peek()).toMatchObject({ready:true,played:Number(mid.played)-1})
  await g.tap('step-next')
  await expect.poll(() => g.peek()).toMatchObject({ready:true,hash:mid.hash})
  await g.tap('take')
  await g.reaches('chamber')
  await g.spot('m0')
  expect(await g.peek()).toMatchObject({tick:mid.tick,hash:mid.hash,guest:true,paused:true})
  await g.tap('m0')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(Number(end.tick)+10)
  await g.tap('pause')
  await g.spot('relay')
  const after=await g.peek()
  expect(after.hash).not.toBe(end.hash)
  await g.tap('relay')
  await g.reaches('relay')
  await g.tap('relay-end')
  await expect.poll(() => g.peek()).toMatchObject({verified:true,hash:after.hash,tick:after.tick})
  await g.tap('take')
  await g.reaches('chamber')
  await g.tap('m4')
  await g.reaches('home')
  g.clean()
})

test('中断房间随行囊跨设备重建，确认前后都不改本机进度', async ({page},info) => {
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(135)
  await g.tap('pause')
  await g.spot('relay')
  const original=await g.peek()
  await g.tap('relay')
  await g.reaches('relay')
  await g.tap('scrub')
  await expect.poll(async()=>Number((await g.peek()).played)).toBeGreaterThan(0)
  await page.evaluate(()=> {
    const host=(window as unknown as {infinity:{game:{hide():void;show():void}}}).infinity
    host.game.hide()
    host.game.show()
  })
  await g.tap('back')
  await g.reaches('chamber')
  expect(await g.peek()).toMatchObject({hash:original.hash,paused:true})
  await g.tap('m4')
  await g.reaches('atlas')
  await g.tap('back')
  await g.reaches('home')
  await g.tap('inbox')
  await g.tap('journey')
  await g.reaches('journey')
  expect(await g.peek()).toMatchObject({visit:original.tick,omitted:false})
  await page.screenshot({path:info.outputPath('cabinet.png')})
  const file=await download(g,info,'pack','journey')
  await g.tap('back')
  await g.reaches('home')
  await deliver(g,file,'journey')
  expect(await g.peek()).toMatchObject({preview:true,visit:original.tick})
  await g.tap('carry')
  await g.reaches('home')
  await g.tap('resume')
  await g.reaches('relay')
  await expect.poll(()=>g.peek()).toMatchObject({ready:true,verified:true,resume:true,tick:original.tick,hash:original.hash})
  await g.tap('back')
  await g.reaches('home')
  await g.tap('resume')
  await g.reaches('relay')
  await g.tap('take')
  await g.reaches('chamber')
  await g.spot('m0')
  expect(await g.peek()).toMatchObject({paused:true,guest:false,tick:original.tick,hash:original.hash})
  await g.tap('m4')
  await g.reaches('home')
  await g.tap('inbox')
  await g.tap('journey')
  await g.reaches('journey')
  expect(await g.peek()).toMatchObject({visit:0,omitted:false})
  await g.tap('switch-journey')
  await g.reaches('home')
  await g.tap('resume')
  await g.reaches('chamber')
  expect(Number((await g.peek()).tick)).toBeGreaterThanOrEqual(Number(original.tick))
  g.clean()
})

const binary=process.env.INFINITY_DESKTOP
test('倒流保留另一条时间线，重演同时保留两套时钟'+(binary?' @travel':''), async({page},info)=>{
  test.slow()
  if (binary) test.setTimeout(450_000)
  const g=await new Game(page,info).open()
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('room:9')
  await g.tap('enter')
  await g.reaches('chamber')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(75)
  await g.tap('glass')
  await g.spot('loom')
  const before=await g.peek()
  expect(before).toMatchObject({level:'平行线',outside:true,lives:1})
  await g.tap('fork')
  await g.tap('loom')
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeLessThan(Number(before.tick)*0.7)
  await g.tap('into')
  await expect.poll(()=>g.peek()).toMatchObject({outside:false,lives:2})
  await g.tap('pause')
  await g.spot('relay')
  const end=await g.peek()
  await g.tap('relay')
  await g.reaches('relay')
  await g.spot('export-reel')
  const start=await g.peek()
  expect(start).toMatchObject({turns:1,forks:1,life:0})
  expect(Number(start.ticks)).toBeGreaterThan(Number(end.tick))
  const file=await download(g,info,'export-reel','relay')
  await g.open()
  await deliver(g,file,'relay')
  await g.tap('relay-end')
  await expect.poll(()=>g.peek()).toMatchObject({turns:1,forks:1,life:1,tick:end.tick,verified:true,hash:end.hash,lives:2})
  await page.screenshot({path:info.outputPath('fork.png')})
  await g.tap('take')
  await g.reaches('chamber')
  await g.spot('m0')
  expect(await g.peek()).toMatchObject({tick:end.tick,hash:end.hash,lives:2,paused:true,guest:true})
  if (binary) {
    const output = info.outputPath('native')
    const script = ['-a','-s','-screen 0 1280x800x24','python3','../../tools/relay_check.py',binary,file,output]
    await promisify(execFile)('xvfb-run',script,{timeout:200_000})
    const record = JSON.parse(await readFile(join(output,'native-relay.json'),'utf8'))
    expect(record.verified).toMatchObject({tick:end.tick,hash:end.hash,lives:2,verified:true})
    expect(record.take).toMatchObject({tick:end.tick,hash:end.hash,lives:2,paused:true,guest:true})
    expect(record.edited.tick).toBeGreaterThan(end.tick as number)
    expect(record.distance).toBeGreaterThan(0.1)
    await g.open()
    await deliver(g,join(output,'infinity-relay.infinity'),'relay')
    await g.tap('relay-end')
    await expect.poll(()=>g.peek()).toMatchObject({turns:1,forks:1,verified:true,lives:2,tick:record.edited.tick,hash:record.edited.hash})
    const reopened = await g.peek()
    await page.screenshot({path:info.outputPath('returned-relay.png')})
    await writeFile(info.outputPath('relay-trip.json'),JSON.stringify({web:end,...record,reopened},null,2)+'\n')
  }
  g.clean()
})
