// Keep the renderer, UI and message port running. Copy the packets that
// reach the existing worklet and replay them on an isolated copy of it.
import {writeFile} from 'node:fs/promises'
import {join} from 'node:path'
import assert from 'node:assert/strict'

export async function coastAudio({p,out,press,screen,peek,shot,clips,render,bundle,wasm,digest,sampleRate}){
 const wait=(key,v)=>p.waitForFunction(([k,v])=>JSON.parse(window.infinity.game.peek())[k]===v,[key,v])
 await press('braid')
 await screen('braid')
 await press('phase-sea')
 await screen('ripple')
 await press('reverse')
 await screen('undertow')
 await p.waitForFunction(()=>window.infinity.voice.state.endsWith('ready'))
 await p.evaluate(()=>{
   const v=window.infinity.voice
   const send=v.send.bind(v)
   window.coast={send,tapes:[]}
   v.send=(bytes,lasting)=>{
     if(!lasting&&bytes[0]===2&&bytes[1]===10&&bytes[2]===11)window.coast.tapes.push([...bytes])
     send(bytes,lasting)
   }
 })
 const events=[]
 const play=async name=>{
   await wait('ready',true)
   await press('return-listen')
   await p.waitForFunction(n=>window.coast.tapes.length===n,events.length+1)
   const command=Buffer.from(await p.evaluate(()=>window.coast.tapes.at(-1)))
   assert.equal(await p.evaluate(()=>navigator.onLine),false)
   const view=await peek()
   assert(command.length>=291&&command.length<=867)
   const rec=render(wasm,command,sampleRate/2)
   clips.set(name,rec)
   await writeFile(join(out,name+'.bin'),command)
   events.push({name,view,packet:digest(command),onset:rec.onset,peak:rec.peak,frames:rec.samples,float32:rec.float32})
   await shot(name)
   console.log(name,rec.onset,rec.float32.slice(0,12))
   return view
 }
 const mono=await play('mono')
 assert.equal(mono.found,2)
 await press('return-ears:1')
 await wait('stereo',true)
 await press('return-grid',.5,1.5/7)
 await wait('solved',true)
 await play('stereo-coast')
 await press('return-save')
 await wait('saved',true)
 await press('return-duet')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).duet?.round===1)
 const mixed=await play('interference')
 const pick=async state=>{
   const bars=state.duet.bars
   const i=bars.indexOf(Math.max(...bars.filter(Number.isFinite)))
   await press('duet-bars',(i+.5)/35)
   await wait('choice',i)
   return i
 }
 const anchor=await pick(mixed)
 await press('duet-cut')
 await p.waitForFunction(a=>JSON.parse(window.infinity.game.peek()).duet?.anchor===a,anchor)
 await wait('found',1)
 const second=await pick(await peek())
 const cut=await play('residual')
 assert(cut.solved&&cut.duet.before===mixed.duet.bars[second])
 await press('duet-reset')
 await p.waitForFunction(()=>JSON.parse(window.infinity.game.peek()).duet?.anchor===-1)
 const restored=await play('recovered')
 assert.deepEqual(restored.duet.bars,mixed.duet.bars)
 assert.equal(events[2].float32,events[4].float32)
 await press('duet-exit')
 await wait('duet',null)
 await press('return-room:2')
 await wait('room',2)
 await press('return-port:2')
 await wait('port',3)
 for(let i=1;i<=5;i++){
   await press('return-less')
   await wait('shift',-i)
   if(i===4)await play('minus-four')
 }
 const aligned=await play('minus-five')
 assert.equal(aligned.found,1)
 await p.evaluate(()=>{
    window.infinity.voice.send=window.coast.send
    delete window.coast
 })
 await press('return-back')
 await screen('ripple')
 await press('wave-back')
 await screen('braid')
 await press('seam-back')
 await screen('home')
 return {events,track:await bundle('undertow.wav',events.map(e=>e.name))}
}
