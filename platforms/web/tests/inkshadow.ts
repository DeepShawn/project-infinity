import {expect} from '@playwright/test'
import type {Game} from './game'
import {article} from './letter'

const plates=Array.from({length:32},(_,i)=>'shadow-t'+i)
const fields=['back','shadow-reset','shadow-undo','shadow-wait','shadow-help','shadow-clock',...plates]
const sample={old:[0,4,8,9,25,26,27,23,7,11,15],live:[0,4,8,9,9,25,26,27,31,31,31]}
const guest={old:[0,4,8,9,25,24,20,16,17,18,22,23,7,11,15],live:[0,4,8,9,9,25,24,20,16,17,18,22,23,27,31]}

async function at(g:Game,shape:Record<string,unknown>){
  await expect.poll(()=>g.peek(),{timeout:20_000}).toMatchObject(shape)
}
async function photo(g:Game,key:string){
  // A state update can precede presentation. Wait for the crossing fade
  // and at least three submissions, then inspect one unselected image.
  const state=await g.peek()
  const actors=[Number(state.here),Number(state.shadow)]
  const {time,submitted}=await g.stats()
  await expect.poll(async()=>{
    const s=await g.stats()
    return s.time>=time+0.32&&s.submitted>=submitted+3
  },{timeout:45_000}).toBe(true)
  await g.capture('shadow-'+key,async image=>{
    const counts=await g.page.evaluate(async({png,actors})=>{
      const engine=(window as {infinity?:{game:{spot(n:string):Float32Array}}}).infinity!.game
      const i=await createImageBitmap(new Blob([Uint8Array.from(atob(png),v=>v.charCodeAt(0))]))
      const d=document.createElement('canvas')
      d.width=i.width;d.height=i.height
      const c=d.getContext('2d')!
      c.drawImage(i,0,0)
      i.close()
      const kx=d.width/innerWidth,ky=d.height/innerHeight
      // Measure the white centre and coral ring inside the two actual
      // touch targets. The red ring must remain visible on shared starts.
      return actors.map((cell,actor)=>{
        const [x,y,w,h]=Array.from(engine.spot('shadow-t'+cell))
        const cx=(x!+w!*0.5)*kx,cy=(y!+h!*0.5)*ky
        const span=Math.min(w!*kx,h!*ky)
        const r=Math.ceil(span*(actor?0.28:0.09))
        const pixels=c.getImageData(Math.floor(cx)-r,Math.floor(cy)-r,2*r+1,2*r+1).data
        let hits=0
        for(let p=0;p<pixels.length;p+=4){
          const a=pixels[p]!,b=pixels[p+1]!,c=pixels[p+2]!
          if(actor?a>201&&a-b>70&&Math.abs(b-c)<52:a>216&&b>207&&c>180&&Math.abs(b-c)<39)hits++
        }
        return hits
      })
    },{png:image.toString('base64'),actors})
    expect(counts[0],key+' 白点 '+actors[0]).toBeGreaterThan(3)
    expect(counts[1],key+' 红环 '+actors[1]).toBeGreaterThan(5)
  })
  expect(await g.peek()).toEqual(state)
}
export async function chase(g:Game,project:string,browser:string,comet=false){
  const {old,live}=comet?guest:sample
  const total=old.length-1, stars=[[4,9],[total,31]]
  await g.fits(['back','walk-return','walk-again','walk-shadow'])
  await g.tap('walk-shadow')
  await g.reaches('inkshadow')
  const start={beat:0,here:0,shadow:0,omitted:0,old,live:[0],stars,caught:0,possible:true,hint:-1,denied:false,solved:false}
  await at(g,start)
  await g.fits(fields)
  const keyboard=project==='desktop',deep=!comet&&project==='phone-webgl'
  await photo(g,comet?'guest':'begin')
  if(deep||comet){
    await article(g,browser,'inkshadow')
    await at(g,start)
  }
  if(deep){
    await g.tap('shadow-t31')
    await at(g,{beat:0,old,live:[0],denied:true})
    for(let i=1;i<=4;i++){
      await g.tap('shadow-wait')
      await at(g,{beat:i,possible:i<2,shadow:old[i],caught:0,here:0})
    }
    await photo(g,'miss')
    await g.tap('shadow-help')
    await at(g,{beat:1,possible:true,old,live:[0,0,0,0,0]})
    await g.tap('shadow-t4')
    await at(g,{beat:2,here:4,shadow:8,possible:true,old,live:[0,0,4]})
    await g.tap('shadow-undo')
    await at(g,{beat:1,here:0,live:[0,0,4]})
    await g.tap('shadow-reset')
    await at(g,start)
  }
  for(let beat=1;beat<=total;beat++){
    const next=live[beat]!,before=live[beat-1]!,wait=before===next
    const state=await g.peek()
    if(!wait)expect((Number(state.open)>>>next)&1).toBe(1)
    if(deep||keyboard){
      if(keyboard)await g.page.keyboard.press('h')
      else await g.tap('shadow-help')
      await at(g,{beat:beat-1,hint:next,old})
    }
    if(keyboard)await g.page.keyboard.press(({0:'Space',1:'d',4:'w',16:'e'} as Record<number,string>)[next-before]!)
    else await g.tap(wait?'shadow-wait':plates[next]!)
    await at(g,{beat,here:next,shadow:old[beat],old,live:live.slice(0,beat+1),hint:-1,caught:beat===total?2:beat>=4?1:0,
      possible:true,denied:false,solved:beat===total})
    if(beat===4&&!comet)await photo(g,'paired')
  }
  await photo(g,comet?'guest-finish':'finish')
  if(deep){
    const r=await g.spot('shadow-clock'),y=r.y+r.h/2
    await g.drag([r.x+r.w-2,y],[r.x+2,y],130)
    await at(g,{beat:0,live,old,caught:0,solved:false})
    await g.tap('shadow-clock')
    await at(g,{beat:5,here:25,live,old,caught:1})
    await g.tap('shadow-t9')
    await at(g,{beat:6,here:9,shadow:27,old,live:[0,4,8,9,9,25,9],solved:false})
    await g.tap('back')
  }else{
    // On the winning screen the middle control now reads 回到画中.
    await g.tap('shadow-wait')
  }
  await g.reaches('inkwalk')
  await at(g,{solved:true,steps:total,cell:[3,3,0]})
}
