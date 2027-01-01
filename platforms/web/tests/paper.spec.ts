import {expect,test,type Page} from '@playwright/test'
import {Game} from './game'

type State = {
  infinity: {
    game: {picture():Promise<Uint8Array>;stats():string; memory_warning():void}
    memory():number
  }
  attempts:string[]
}

// Only withhold device APIs. The actual engine, renderer, workers, input,
// canvas, IndexedDB and service worker all run without interception.
async function deny(page:Page) {
  await page.addInitScript(()=>{
    Object.defineProperty(navigator, 'gpu', {value: undefined, configurable:true})
    const state=window as unknown as State
    state.attempts=[]
    const get=HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext = new Proxy(get,{
      apply(target,view,args) {
        if (view.id==='view') state.attempts.push(args[0])
        if (['webgl','webgl2','experimental-webgl','webgpu'].includes(args[0])) return null
        return Reflect.apply(target,view,args)
      }
    })
  })
}
async function frame(g:Game,name:string){
  await g.capture(name)
  const v=await g.page.evaluate(async()=>{
    const {game,memory}=(window as unknown as State).infinity
    const canvas=document.querySelector<HTMLCanvasElement>('canvas#view')!
    const {width:w,height:h}=canvas
    const context=canvas.getContext('2d')!
    const pixels=context.getImageData(0,0,w,h).data
    const raw=await game.picture()
    const palette=new Set<number>()
    let diff=0,mid=0,lit=0,blueFoot=0,foot=0
    for(let k=0;k<pixels.length;k+=4){
      if(pixels[k]!==raw[k]||pixels[k+1]!==raw[k+1]||pixels[k+2]!==raw[k+2]||pixels[k+3]!==raw[k+3])diff++
      const a=pixels[k]!,b=pixels[k+1]!,c=pixels[k+2]!
      palette.add((a>>3)*1024+(b>>3)*32+(c>>3))
      if(k/4>w*h*.78&&k/4<w*h*.9){
        foot++
        if(c>a+25&&c>b+10)blueFoot++
      }
      if(a+b+c>420)lit++
      else if(a+b+c>90)mid++
    }
    return {w,h,bytes:raw.length,colors:palette.size,lit,mid,diff,skyBelow:blueFoot/foot,memory:memory(),stats:JSON.parse(game.stats())}
  })
  console.log('Paper',name,JSON.stringify(v))
  expect(v.stats).toMatchObject({backend:'Canvas2D',tier:0,limited:true})
  expect(v.w*v.h).toBeLessThan(512000)
  expect(v.bytes).toBe(4*v.w*v.h)
  expect(v.diff).toBe(0)
  expect(v.colors).toBeGreaterThan(18)
  expect(v.lit).toBeGreaterThan(40)
  expect(v.mid).toBeGreaterThan(160)
  return v
}

test('纸上星海 · 没有图形接口，从首页到练习并接手 @layout', async({page},info)=>{
  const g=new Game(page,info)
  await deny(page)
  await page.goto('./?tier=3')
  await g.ready()
  await g.spot('rooms')
  expect(await page.evaluate(()=>(window as unknown as State).attempts)).toEqual(['webgl2','2d'])
  await g.settle(2.7)
  const title=await frame(g,'title')
  expect(title.stats.choice).toBe(3)
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.tap('enter')
  await g.reaches('chamber')
  await g.spot('pause')
  await frame(g,'inside')
  await g.tap('pause')
  await g.spot('lesson')
  const mine=await g.peek()
  await g.tap('lesson')
  await g.reaches('relay')
  await expect.poll(()=>g.peek()).toMatchObject({ready:true,cue:0,played:58,held:false})
  await g.tap('take')
  await g.reaches('chamber')
  await g.tap('m0')
  await g.spot('pause')
  const {width,height}=page.viewportSize()!
  if(info.project.name==='desktop')await page.mouse.click(width/2,height/2)
  else await page.touchscreen.tap(width/2,height/2)
  await expect.poll(()=>g.peek()).toMatchObject({guest:true,held:true})
  await frame(g,'grasp')
  await g.tap('pause')
  await g.tap('m4')
  await g.spot('lesson')
  expect(await g.peek()).toEqual(mine)
  g.clean()
})

test('纸上星海 · 旋转设备、回收图册、恢复沙盒时钟',async({page},info)=>{
  const g=new Game(page,info)
  await page.goto('./wiki.html')
  await page.locator('#q').fill('--paper')
  const guide=page.locator('#softdraw')
  await expect(guide).toBeVisible()
  await expect(guide).toContainText('.\\infinity.exe --paper')
  await expect(guide).toContainText('正常退出或切到后台不算')
  await expect(guide.locator('a[href="#carry"]')).toHaveCount(1)
  await page.locator('#q').fill('纸上星海')
  await expect(page.locator('article:visible')).toHaveCount(1)
  await page.locator('#softdraw a[href="./?gpu=paper"]').click()
  await page.waitForURL(/\?gpu=paper$/)
  await g.ready()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:2')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',bodies:3})
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(42)
  const v=await frame(g,'orbit')
  const tick=Number((await g.peek()).tick)
  await page.setViewportSize({width:812,height:375})
  await g.settle(.65)
  const w=await frame(g,'wide')
  expect(w.w).toBeGreaterThan(w.h)
  expect(w.w).not.toBe(v.w)
  await page.evaluate(()=>(window as unknown as State).infinity.game.memory_warning())
  await page.setViewportSize({width:320,height:640})
  await g.settle(.7)
  const x=await frame(g,'portrait')
  expect(x.h).toBeGreaterThan(x.w)
  expect(Number((await g.peek()).tick)).toBeGreaterThan(tick)
  expect(await g.peek()).toMatchObject({scene:'eight',bodies:3})
  g.clean()
})

test('纸上星海 · 穿过宇宙网落在法则前，再进房间',async({page},info)=>{
  test.slow()
  const g=new Game(page,info)
  await deny(page)
  await page.goto('./')
  await g.ready()
  await g.tap('explore')
  await g.reaches('explore')
  expect(Number((await g.peek()).lg)).toBeGreaterThan(24)
  await g.tap('core')
  const read:string[]=[]
  await expect.poll(async()=>{
    const s=await g.peek()
    const lg=Number(s.lg)
    const stage=lg>23?'web':lg>17?'galaxy':lg>9?'planets':lg>5?'descent':undefined
    if(stage&&!read.includes(stage)){
      read.push(stage)
      await g.capture(stage)
    }
    // The camera can land before the worker finishes its first tiles.
    return s.feet===true&&s.flying===false&&s.solid===true&&lg<0.6
  },{timeout:200_000,intervals:[320]}).toBe(true)
  await g.settle(1)
  const v=await frame(g,'ground')
  expect(v.stats.terrainDrawn).toBeGreaterThan(0)
  // Home seed 7 lands in a wood 891 m above sea level. Treating 2%
  // of the altitude as a clip distance showed sky under our feet.
  expect(v.skyBelow).toBeLessThan(.1)
  expect(v.mid+v.lit).toBeGreaterThan(v.w*v.h*0.15)
  await g.tap('core')
  await g.reaches('chamber')
  await g.spot('pause')
  await frame(g,'law')
  g.clean()
})

test('纸上星海 · 三次收走真正的 WebGL 设备后，原地接着飞',async({page,browserName},info)=>{
  test.skip(browserName!=='chromium','用 Chromium 的 WEBGL_lose_context 强制回收设备')
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:2')
  await expect.poll(()=>g.peek()).toMatchObject({scene:'eight',bodies:3})
  await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(40)
  for(let n=1;n<=3;n++){
    expect((await g.stats()).backend).toBe('Gl')
    const before=await g.peek()
    const next=page.waitForEvent('load')
    await page.evaluate(()=>{
      const ext=document.querySelector<HTMLCanvasElement>('#view')!.getContext('webgl2')?.getExtension('WEBGL_lose_context')
      if(!ext)throw new Error('缺少 WEBGL_lose_context')
      ext.loseContext()
    })
    await next
    await g.ready()
    await g.reaches('sandbox')
    expect(await page.evaluate(()=>sessionStorage.getItem('losses'))).toBe(String(n))
    const paused=await g.peek()
    expect(paused).toMatchObject({scene:'eight',bodies:3,lines:before.lines,active:before.active,lever:0})
    expect(Number(paused.tick)).toBeGreaterThanOrEqual(Number(before.tick))
    await g.spot('lever')
    expect((await g.peek()).tick).toBe(paused.tick)
    await g.tap('lever')
    await expect.poll(async()=>Number((await g.peek()).tick)).toBeGreaterThan(Number(paused.tick))
    console.log('Resumed',n,(await g.stats()).backend,before.tick,paused.tick,(await g.peek()).tick)
  }
  await frame(g,'recovered')
  g.clean()
})

test('纸上星海 · 连二维画布也无法创建时，解释原因并能重试',async({page},info)=>{
  await page.addInitScript(()=>{
    if(sessionStorage.getItem('retried')) return
    const get=HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext=new Proxy(get,{
      apply(target,view,args){
        return view.id==='view'?null:Reflect.apply(target,view,args)
      }
    })
  })
  await page.goto('./?gpu=paper')
  await expect(page.locator('#note')).toContainText('浏览器未能创建二维画布')
  await page.evaluate(()=>sessionStorage.setItem('retried','1'))
  const g=new Game(page,info)
  await page.getByRole('button',{name:'再试一次'}).click()
  await g.ready()
  await g.spot('rooms')
  expect((await g.stats()).backend).toBe('Canvas2D')
  g.clean()
})

test('纸上星海 · 同一页拒绝两个加速接口后，仍能展开 @gpu',async({page,browserName},info)=>{
  await deny(page)
  await page.goto('./?gpu=webgpu')
  await expect(page.locator('#note')).not.toContainText('宇宙没能展开')
  await page.waitForFunction(()=>!!(window as unknown as State).infinity)
  const g=new Game(page,info)
  await g.ready()
  const attempts=await page.evaluate(()=>(window as unknown as State).attempts)
  expect(attempts.slice(-2)).toEqual(['webgl2','2d'])
  expect((await g.stats()).backend).toBe('Canvas2D')
  await g.tap('rooms')
  await g.reaches('atlas')
  await g.spot('enter')
  if(browserName==='chromium')await page.screenshot({path:info.outputPath('paper-atlas.png')})
  g.clean()
})
test('纸上星海 · 实验室六个场景按实测接口记账',async({page,browserName},info)=>{
  test.slow()
  await deny(page)
  const g=new Game(page,info)
  await page.goto('./lab.html?quick=1')
  type Meter={lab?:{done:boolean; paces:Record<string,import('../src/film').Pace>}}
  await page.waitForFunction(()=>(window as Meter).lab?.done,undefined,{timeout:100_000})
  await expect(page.locator('#paper')).toBeChecked()
  await expect(page.locator('#paper')).toBeDisabled()
  await expect(page.locator('#choose input:checked')).toHaveCount(1)
  await expect(page.locator('#choose input:disabled')).toHaveCount(4)
  await page.locator('#roll').click()
  await expect(page.locator('#stage')).toBeVisible()
  await expect(page.locator('#stage')).toBeHidden({timeout:210_000})
  const data=await page.evaluate(()=>(window as Meter).lab!.paces)
  console.log('Software scenes',JSON.stringify(data))
  expect(Object.keys(data)).toEqual(['0 0','1 0','2 0','3 0','4 0','5 0'])
  for(const p of Object.values(data)){
    expect(p).toMatchObject({backend:'Canvas2D',tier:0})
    expect(p.frames).toBeGreaterThanOrEqual(2)
    expect(p.fps).toBeCloseTo(1000*p.frames/p.elapsed,6)
    expect(Math.max(p.width,p.height)).toBeLessThanOrEqual(480)
  }
  for(const key of ['3 0','4 0']){
    const ground=data[key]!
    expect(ground.terrainDrawn).toBeGreaterThan(0)
    expect(ground.pieces).toBeGreaterThan(0)
    expect(ground.pieces).toBeLessThanOrEqual(ground.pieceLimit)
    expect(ground.terrainIndices).toBe(0)
    await expect(page.locator('#pace')).toContainText(`分区 ${ground.pieces}/${ground.pieceLimit}`)
    await expect(page.locator('#words')).toContainText(`分区保留 ${ground.pieces}/${ground.pieceLimit}，按距离选网格步长`)
  }
  const hole=data['5 0']!
  expect(hole.lensBytes).toBeGreaterThan(0)
  expect(hole.lensBytes).toBe(4*hole.lensWidth*hole.lensHeight)
  await expect(page.locator('#pace')).toContainText('纸上星海')
  await expect(page.locator('#words')).toContainText('Canvas2D')
  await page.locator('#pace').scrollIntoViewIfNeeded()
  if(browserName==='chromium')await page.screenshot({path:info.outputPath('meter.png')})
  g.clean()
})
