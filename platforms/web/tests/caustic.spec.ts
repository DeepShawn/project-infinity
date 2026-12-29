import {writeFile} from 'node:fs/promises'
import {expect, test} from '@playwright/test'
import {Game} from './game'

type Beam = [number, number, number, number]
type RecordView = {
  task:number; source:[number,number,number]; images:Beam[]; edges:number
  burn:number[]; guest:number[]; pulses:[number,number][]; events:[number,number,number][]
  t:number; duration:number; lit:[number,number][]; ready:boolean; score:number
  album:number; record:number[]; running:boolean; guide:boolean
  hint:boolean; glass:boolean; table:boolean; focus:number
}
const read=(g:Game)=>g.peek() as unknown as Promise<RecordView>
const match=(g:Game, data:Partial<RecordView>)=>expect.poll(()=>read(g)).toMatchObject(data)
const names=(...keys:string[])=>keys.map(k=>'lens-'+k)
const controls=names('back','table','guide','task:0','task:1','task:2','task:3','task:4','task:5',
  'span:0','span:1','x:0','x:1','y:0','y:1','chart','zero','play','next','clock')
const photo=names('recall','hint','shoot')
const cells=(paths:number,pulses=1)=>Array.from({length:paths*pulses},(_,i)=>
    'lens-echo:'+(6*Math.floor(i/pulses)+i%pulses))

async function enter(g:Game){
  await g.tap('braid')
  await g.reaches('braid')
  await g.fits(['caustic','narrows','dark-star','seventh','seam-back'])
  await g.tap('caustic')
  await g.reaches('caustic')
}

async function setPoint(g:Game,x:number,y:number){
  const b=await g.spot('lens-chart')
  await g.page.touchscreen.tap(b.x+b.w*(.5+x/64),b.y+b.h*(.5-y/48))
  await expect.poll(async()=> (await read(g)).source.slice(1)).toEqual([x,y])
}

test('一星五影 · 星点、目镜和十五个独立时刻 @layout @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await match(g,{task:0,source:[1,15,12],album:0,edges:384})
  await g.fits([...controls,...photo,...names('inspect','glass')])
  await g.fits([...controls,...photo,'lens-sky'])
  await g.capture('lens-first')
  const before=await read(g)
  expect(before.images).toHaveLength(3)
  await g.tap('lens-chart')
  await match(g,{source:[1,0,0],score:2,focus:0,ready:false})
  await g.tap('lens-table')
  await g.fits([...controls,...photo,...cells(5)])
  await g.tap('lens-echo:24')
  await match(g,{score:5,focus:4,ready:true})
  await g.tap('lens-shoot')
  await match(g,{record:[1,0,0],album:1})
  await g.tap('lens-task:4')
  await g.tap('lens-x:0')
  await g.tap('lens-y:1')
  await match(g,{task:4,source:[1,5,8],burn:[86,1],t:0,lit:[],ready:false})
  await g.tap('lens-table')
  await g.fits([...controls,...photo,...cells(5,3)])
  await g.tap('lens-echo:7')
  await match(g,{ready:true,score:3,focus:1,lit:[[0,3],[2,0],[1,1]]})
  const boat=await read(g)
  expect(boat.events).toHaveLength(15)
  expect(boat.t).toBeCloseTo(2.1836778629292146,10)
  expect(boat.t-boat.events[4]![2]).toBeCloseTo(.021202051895756746,10)
  for(const [i,j,t] of boat.events) expect(t).toBeCloseTo(boat.pulses[i]![1]+4*boat.images[j]![3],10)
  await g.capture('lens-flashes')
  await g.tap('lens-shoot')
  await match(g,{album:2,record:[1,5,8]})
  await g.tap('lens-guide')
  await g.fits(['lens-close'])
  await g.capture('lens-guide')
  await g.tap('lens-close')
  await match(g,{...boat,album:2,record:[1,5,8]})
  await g.tap('lens-back')
  await match(g,{table:false})
  await g.capture('lens-boat')
  await g.tap('lens-task:5')
  await g.fits([...controls,...names('guest','dock','glass','inspect')])
  await g.tap('lens-back')
  await g.reaches('braid')
  g.clean()
})

// Aim away and then at the exact centre. Compare the two real buffers
// with the overlay off. The five stationary points are known independently
// for this source (three axial roots and an equilateral pair).
const centres=[[.3,-Math.sqrt(.75)],[.3,Math.sqrt(.75)],[-1.049669726,0],[1.154598691,0],[.495071035,0]] as const
async function light(g:Game, key:string){
  const rect=await g.spot('lens-sky')
  let peaks:number[]=[]
  await g.capture(key,async buffer=>{
    peaks=await g.page.evaluate(async({rect,centres,src})=>{
      const blob=new Blob([Uint8Array.from(atob(src),c=>c.charCodeAt(0))],{type:'image/png'})
      const b=await createImageBitmap(blob)
      const c=new OffscreenCanvas(b.width,b.height).getContext('2d')!
      c.drawImage(b,0,0)
      const sx=b.width/innerWidth,sy=b.height/innerHeight
      b.close()
      return centres.map(([a,d])=>{
        const x=(rect.x+rect.w*(.5+a/4.56))*sx, y=(rect.y+rect.h*(.5-d/4.56))*sy
        const data=c.getImageData(Math.floor(x)-2,Math.floor(y)-2,5,5).data
        let best=0
        for(let i=0;i<data.length;i+=4)best=Math.max(best,data[i]!)
        return best
      })
    },{rect,centres,src:buffer.toString('base64')})
  })
  expect(peaks).toHaveLength(5)
  return peaks
}

test('一星五影 · 关闭全部标线，五处成像都跟随光源 @gpu',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  await g.tap('lens-glass')
  await match(g,{glass:true})
  await g.settle(.3)
  const dark=await light(g,'lens-offset')
  await g.tap('lens-chart')
  await match(g,{glass:true,source:[1,0,0]})
  await g.settle(.3)
  const bright=await light(g,'lens-centre')
  const sky=await read(g)
  await writeFile(info.outputPath('rays.json'),JSON.stringify({centres,dark,bright,sky},null,2))
  expect(sky.images).toHaveLength(5)
  for(const [j,[x,y]] of centres.entries()){
    expect(sky.images[j]![0]).toBeCloseTo(x,7)
    expect(sky.images[j]![1]).toBeCloseTo(y,7)
    expect(bright[j]!,JSON.stringify({dark,bright})).toBeGreaterThan(dark[j]!+60)
  }
  g.clean()
})

test('一星五影 · 照着 Wiki 拍五张底片，重启动后调回 @album',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  const originals=[]
  const shots:[[number,number,number],number][]=[
    [[1,5,6],24],[[2,7,0],0],[[1,-1,9],24],[[0,0,2],12],[[1,5,8],7]
  ]
  for(const [i,[source,cell]] of shots.entries()){
    if(i)await g.tap('lens-task:'+i)
    await match(g,{task:i,table:false,album:i})
    await setPoint(g,source[1],source[2])
    await match(g,{source})
    await g.tap('lens-table')
    await g.tap('lens-echo:'+cell)
    await match(g,{ready:true})
    const v=await read(g)
    originals.push(v)
    await g.tap('lens-shoot')
    await match(g,{record:source,album:i+1})
    await g.capture('lens-saved-'+i)
  }
  await page.reload()
  await g.ready()
  await enter(g)
  await match(g,{album:5,task:4,record:[1,5,8],table:false})
  for(const old of originals){
    await g.tap('lens-task:'+old.task)
    await g.tap('lens-recall')
    await match(g,{t:old.t,source:old.source,record:old.source,ready:true,score:old.score,lit:old.lit,album:5})
  }
  await writeFile(info.outputPath('album.json'),JSON.stringify(originals,null,2))
  g.clean()
})

test('一星五影 · 反投影选星、键盘调相和渡口往返 @desktop',async({page},info)=>{
  test.slow()
  const g=await new Game(page,info).open()
  await enter(g)
  const r=await g.spot('lens-sky')
  const choose=async(x:number,y:number)=>{
    const px=Math.round(r.x+r.w*(.5+x/4.56)),py=Math.round(r.y+r.h*(.5-y/4.56))
    if(info.project.name==='desktop')await page.mouse.click(px,py)
    else await page.touchscreen.tap(px,py)
    const u=((px-r.x)/r.w-.5)*4.56,v=(.5-(py-r.y)/r.h)*4.56
    const m=.8/((u+.2)**2+v*v),n=.2/((u-.8)**2+v*v)
    return [1,Math.round((u-m*(u+.2)-n*(u-.8))*32),Math.round((v-m*v-n*v)*32)] as [number,number,number]
  }
  const source=await choose(.512,.927)
  await match(g,{source})
  expect(Math.abs(source[1]-5)+Math.abs(source[2]-6)).toBeLessThanOrEqual(2)
  const image=await read(g)
  expect(image.images.some(([x,y])=>Math.hypot(x-.512,y-.927)<.08)).toBe(true)
  const miss=await choose(-.2,0)
  expect(Math.max(Math.abs(miss[1]),Math.abs(miss[2]))).toBeGreaterThan(32)
  await g.settle(.24)
  await match(g,image)
  const key=(value:string)=>page.keyboard.press(value)
  await key('2')
  await match(g,{task:1,source:[2,7,1]})
  await key('ArrowDown')
  await match(g,{ready:true,source:[2,7,0],score:2,t:0})
  await key('c')
  await match(g,{album:1})
  await key('Enter')
  await match(g,{ready:false})
  await key('r')
  await match(g,{ready:true,t:0})
  await key('q')
  await match(g,{table:true})
  await key('Escape')
  await match(g,{table:false})
  await key('6')
  await match(g,{task:5,guest:[0,0]})
  await g.tap('lens-dock')
  await g.reaches('narrows')
  await g.tap('burn-trip:2')
  await g.tap('burn-angle:0')
  await expect.poll(()=>g.peek()).toMatchObject({speed:86,angle:5})
  const times=(await g.peek()).times as unknown as number[]
  await g.tap('burn-back')
  await g.reaches('caustic')
  const voyage=await read(g)
  expect(voyage).toMatchObject({task:5,source:[2,8,1],guest:[86,1],burn:[86,1],album:1})
  expect(voyage.pulses.map(x=>x[1])).toEqual(times.filter(t=>t>0))
  expect(voyage.events).toHaveLength(15)
  await g.capture('lens-linked')
  await g.tap('lens-guest')
  await match(g,{guest:[86,1],burn:[0,0],pulses:[[7,0]]})
  await g.tap('lens-guest')
  await match(g,voyage)
  g.clean()
})
