import { expect, test } from '@playwright/test'
import { Game } from './game'

test('光子环 · 黑洞之宴，移动相机时重算透镜 @gpu', async ({page,browserName},info) => {
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:4')
  await expect.poll(async ()=>(await g.peek()).scene).toBe('feast')
  await expect.poll(async ()=>Number((await g.peek()).tick)).toBeGreaterThan(20)
  const before=await g.peek()
  await g.capture('shadow-far')
  const [dark,middle,bright]=await g.shades()
  expect(dark).toBeGreaterThan(.4)
  expect(middle+bright).toBeGreaterThan(.004)
  // Device-space silhouette comparisons against analytic angles are in the
  // renderer readback test. Here we exercise the shipping touch path.
  if(browserName==='chromium'){
    const {width,height}=page.viewportSize()!
    await g.spread([width*.46,height*.48],38,Math.min(width*.62,210),200)
    await expect.poll(async ()=>Number((await g.peek()).lg)).toBeLessThan(Number(before.lg)-.16)
    await g.capture('shadow-close')
  }
  g.clean()
})

type Ray = {
  state: 'horizon' | 'infinity' | 'open'
  at: [number,number]
  angle: number
  shadow: number
  observer: number
  phi: number
  impact: number
  inverse: number
  points: number
}

test('光子环 · 指尖测光穿过临界角，松手不写入历史 @gpu @layout', async ({page,browserName}, info) => {
  test.slow()
  const g=await new Game(page,info).open()
  await g.tap('table')
  await g.reaches('sandbox')
  await g.tap('scene:4')
  await expect.poll(async ()=>Number((await g.peek()).tick)).toBeGreaterThan(5)
  await g.tap('lever')
  await expect.poll(async ()=>(await g.peek()).lever).toBe(0)
  const before=await g.peek()
  expect(before.scene).toBe('feast')
  expect(before.needle).toBeNull()
  const read=async ()=>(await g.peek()).needle as unknown as Ray | null
  const {width:w,height:h}=page.viewportSize()!
  const x=w/2, y=h/2
  const focal=y/(.42+.20*Math.min(1,Math.max(0,(h/w-1)/.5)))
  const c=browserName==='chromium' && info.project.name!=='desktop'
    ? await page.context().newCDPSession(page) : null
  if(c) await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:1}]})
  else { await page.mouse.move(x,y); await page.mouse.down() }
  const waitFor=async (state:Ray['state'])=>{
    await expect.poll(async ()=>(await read())?.state,{timeout:30_000}).toBe(state)
    return (await read())!
  }
  const center=await waitFor('horizon')
  // The temporary optical readout occupies part of the clock button.
  const entrance=()=>page.evaluate(() => !!(window as Window & {
    infinity?: {game: {spot(name:string): Float32Array | undefined}}
  }).infinity?.game.spot('photon-clock'))
  await expect.poll(entrance).toBe(false)
  expect(center.angle).toBeLessThan(.002)
  expect(center.inverse).toBe(1)
  expect(center.points).toBeGreaterThanOrEqual(2)
  const r=center.observer
  // Cone of capture from the Schwarzschild first integral, derived
  // independently of the image, the pointer angles and the integrator.
  const critical=Math.asin(1.5*Math.sqrt(3*(1-1/r))/r)
  expect(center.shadow).toBeCloseTo(critical,11)
  const rim=Math.tan(critical)*focal
  const move=async (d:number)=>{
    if(c) await c.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:x+d,y,id:1}]})
    else await page.mouse.move(x+d,y)
    await expect.poll(async ()=>Math.abs((await read())?.at[0]!-(x+d)),{timeout:30_000}).toBeLessThan(1.1)
    const p=(await read())!
    const expected=Math.atan(Math.hypot(p.at[0]-x,p.at[1]-y)/focal)
    expect(p.angle).toBeCloseTo(expected,6)
    expect(p.impact).toBeCloseTo(Math.sin(expected)*r/Math.sqrt(1-1/r),5)
    return p
  }
  const inwards=await move(Math.floor(.8*rim))
  expect(inwards.state).toBe('horizon')
  expect(inwards.phi).toBeGreaterThan(center.phi)
  const edge=await move(Math.ceil(rim*1.065)+1)
  expect(edge.state).toBe('infinity')
  expect(edge.inverse).toBe(0)
  expect(edge.phi).toBeGreaterThan(Math.PI)
  await g.capture('ray-ring')
  const outside=await move(Math.ceil(2.4*rim))
  expect(outside.state).toBe('infinity')
  expect(outside.phi).toBeLessThan(edge.phi)
  if(c) await c.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]})
  else await page.mouse.up()
  await expect.poll(read).toBeNull()
  await expect.poll(entrance).toBe(true)
  expect(await g.peek()).toMatchObject({tick:before.tick,hash:before.hash,pick:-1,lg:before.lg,lines:before.lines})
  if(c) {
    await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:2}]})
    await waitFor('horizon')
    await c.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y,id:2},{x:x+40,y:y+20,id:3}]})
    await expect.poll(read).toBeNull()
    await c.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:x-22,y:y-10,id:2},{x:x+62,y:y+30,id:3}]})
    await expect.poll(async ()=>Number((await g.peek()).lg)).toBeLessThan(Number(before.lg)-.1)
    await c.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]})
    await c.detach()
  }
  g.clean()
})
