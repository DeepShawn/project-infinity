import {expect,test} from '@playwright/test'
import {readFile,writeFile} from 'node:fs/promises'
import {execFile} from 'node:child_process'
import {createHash} from 'node:crypto'
import {join} from 'node:path'
import {promisify} from 'node:util'
import {Game} from './game'
import {editor,enter,exportCard,form,reading,separate,solve} from './loom-tools'

const desktop=process.env.INFINITY_DESKTOP
if(desktop){
  test('触屏试通后寄出三重廊，原生解题，网页再读题笺 @travel',async({page},info)=>{
    test.setTimeout(535_000)
    const g=await new Game(page,info).open()
    await editor(g)
    await g.tap('loom-more:0')
    await expect.poll(()=>form(g)).toMatchObject({goal:20.14286,guest:false,tested:false,lengths:[5,7,10]})
    const web=await solve(g,5,true,'creator')
    const tested=await form(g)
    const src=info.outputPath('three-halls.infinity')
    const bytes=await exportCard(g,src)
    const code=bytes.toString('base64url')
    await g.capture('outgoing')
    const output=info.outputPath('native')
    await promisify(execFile)('xvfb-run',['-a','-s','-screen 0 1280x800x24','python3','../../tools/loom_check.py',desktop,src,output],{timeout:250_000})
    const record=JSON.parse(await readFile(join(output,'native-loom.json'),'utf8'))
    const last=record.readings[5]
    expect(record.desk).toMatchObject({guest:true,tested:false,goal:tested.goal,lengths:tested.lengths})
    expect(record.result).toMatchObject({guest:true,tested:true,goal:tested.goal})
    expect(last).toMatchObject({path:web.path,links:web.links,ratio:web.ratio,period:web.period,met:true,stamped:false})
    expect(last.horizon).toBeCloseTo(web.horizon!,8)
    expect(last.parts).toHaveLength(web.parts.length)
    for(const [i,v] of web.parts.entries())expect(last.parts[i]).toBeCloseTo(v,8)
    const incoming=join(output,'three-halls.infinity')
    expect(await readFile(incoming)).toEqual(bytes)
    await g.open()
    await g.tap('inbox')
    const wait=page.waitForEvent('filechooser')
    await g.tap('open-file')
    await (await wait).setFiles(incoming)
    await g.reaches('loom')
    const returned=await form(g)
    expect(returned).toMatchObject({guest:true,tested:false,lengths:tested.lengths,goal:tested.goal})
    expect(returned.wire).toBeUndefined()
    await enter(g)
    const start=await reading(g)
    expect(start).toMatchObject({links:separate,met:false,stamped:false,horizon:15})
    await g.capture('start')
    const sha256=createHash('sha256').update(bytes).digest('hex')
    await writeFile(info.outputPath('loom-trip.json'),JSON.stringify({web,tested,record,returned,start,code,sha256},null,2)+'\n')
    g.clean()
  })
}
