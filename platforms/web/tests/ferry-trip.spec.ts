import { expect, test } from '@playwright/test'
import { readFile,writeFile,stat } from 'node:fs/promises'
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { Game } from './game'

const native = process.env.INFINITY_DESKTOP
if(native){
  test('航图从网页发出，在原生窗口相会，将两条历史送回网页 @travel',async({page},info)=>{
    test.setTimeout(390_000)
    const g=await new Game(page,info).open()
    await g.tap('harbor')
    await g.reaches('harbor')
    await g.tap('ferry-map:3')
    await g.tap('ferry-rule')
    await g.tap('ferry-axis:2')
    await g.tap('ferry-inc')
    await expect.poll(async () => (await g.peek()).time).toBe(270)
    expect(await g.peek()).toMatchObject({axis:2,course:2,index:15,gate:120,turn:1,flying:false})
    await g.tap('ferry-launch')
    await g.spot('ferry-file')
    const web=await g.peek()
    expect(web).toMatchObject({mode:'author',time:270,line:1,turn:1,index:15,thrust:0,flying:true,paused:true})
    await page.screenshot({path:info.outputPath('author.png')})
    const wait=page.waitForEvent('download')
    await g.tap('ferry-file')
    const path=info.outputPath('ferry.infinity')
    await (await wait).saveAs(path)
    await g.tap('ferry-post')
    await g.reaches('postlight')
    await g.spot('post-launch')
    expect(await g.peek()).toMatchObject({task:3,gate:120,turn:1,finished:false,hash:web.hash})
    await g.tap('post-launch')
    await g.spot('post-letter:1')
    const webMail=await g.peek()
    expect(webMail).toMatchObject({task:3,selected:0,sent:[145,195,245],passed:0,success:false,finished:true})
    const timing=webMail.arrivals as unknown as number[]
    expect(webMail.received).toEqual([0,1,2].sort((a,b)=>timing[a]!-timing[b]!))
    expect((webMail.images as unknown as number[]).length).toBeGreaterThan(0)
    await g.capture('web-mail')
    await g.tap('post-letter:1')
    await expect.poll(async ()=>(await g.peek()).focus).toBe(timing[1])
    const picked=await g.peek()
    expect((picked.images as unknown as number[])[Number(picked.selected)]).toBeCloseTo(195,6)
    await g.tap('post-visit')
    await g.reaches('sandbox')
    await g.spot('menu')
    const webPast=await g.peek()
    expect(webPast).toMatchObject({lines:2,active:1,twin:0,tick:198,lever:0,dim:4})
    await g.capture('web-past')
    const output=info.outputPath('native')
    await promisify(execFile)('xvfb-run', ['-a','-s','-screen 0 1280x800x24','python3','../../tools/ferry_check.py',native,path,output], {timeout:190_000})
    const record=JSON.parse(await readFile(join(output,'native-ferry.json'),'utf-8'))
    expect(record.station).toMatchObject({task:3,gate:120,hash:web.hash,success:false,finished:false})
    expect(record.mail.received).toEqual(webMail.received)
    for (const key of ['arrivals','images'] as const) {
      const values=webMail[key] as unknown as number[]
      expect(record.mail[key]).toHaveLength(values.length)
      for (const [i,v] of values.entries()) expect(record.mail[key][i]).toBeCloseTo(v,7)
    }
    expect(record.chosen.selected).toBe(picked.selected)
    expect(record.history).toMatchObject({selected:picked.selected,time:195,tick:webPast.tick,hash:webPast.hash,passed:0})
    expect(record.original).toMatchObject({mode:'letter',target:web.hash,success:false})
    expect(record.forecast).toMatchObject({flying:false,hash:web.hash,success:false})
    expect(record.arrived).toMatchObject({flying:true,success:true,hash:web.hash,tick:web.tick,passed:0})
    await g.open()
    await g.tap('inbox')
    const chooser=page.waitForEvent('filechooser')
    await g.tap('open-file')
    const file=join(output,'infinity-orbits.infinity')
    await (await chooser).setFiles(file)
    await g.reaches('sandbox')
    await g.spot('menu')
    const reopened=await g.peek()
    expect(reopened).toMatchObject({lines:2,active:1,twin:0,dim:4,hash:web.hash,tick:web.tick,lever:0,bodies:3})
    await page.screenshot({path:info.outputPath('received.png')})
    const sizes={card:(await stat(path)).size,world:(await stat(file)).size}
    const sha = async (source:string) => createHash('sha256').update(await readFile(source)).digest('hex')
    const sha256 = {card:await sha(path),world:await sha(file)}
    await writeFile(info.outputPath('ferry-trip.json'),JSON.stringify({web,webMail,picked,webPast,...record,reopened,sizes,sha256},null,2)+'\n')
    g.clean()
  })
}
