import { execFileSync } from 'node:child_process'
import { setTimeout as settle } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { browser, isolated, production } from './harness.mjs'

const live=process.argv.includes('--live')
const preview=live?await (await import('vite')).preview({logLevel:'error'}):null
const service=preview?{url:'http://127.0.0.1:15175',close:()=>preview.close()}:await production()
console.log(live?'Rust / local images and dossier':'HTTP fixtures / missing dossier fallback')
const mib=bytes=>+(bytes/1048576).toFixed(2)
const rows=[]
async function sample(round) {
  const b=await browser()
  try {
    const {p,issues}=await isolated(b,service.url,1440,900)
    const cdp=await p.context().newCDPSession(p)
    const system=await b.newBrowserCDPSession()
    await cdp.send('Performance.enable')
    async function metrics(){
      const {metrics}=await cdp.send('Performance.getMetrics')
      return Object.fromEntries(metrics.map(m=>[m.name,m.value]))
    }
    async function memory(){
      // Identify this page's renderer from its main-frame metadata, never a global Chrome total.
      const frame=(await cdp.send('Page.getFrameTree')).frameTree.frame.id
      const events=[]
      const collect=({value})=>events.push(...value)
      cdp.on('Tracing.dataCollected',collect)
      await cdp.send('Tracing.start',{categories:'disabled-by-default-devtools.timeline,devtools.timeline'})
      const done=new Promise(resolve=>cdp.once('Tracing.tracingComplete',resolve))
      await cdp.send('Tracing.end');await done
      cdp.off('Tracing.dataCollected',collect)
      const frames=events.flatMap(e=>e.args?.data?.frames??[])
      const renderers=(await system.send('SystemInfo.getProcessInfo')).processInfo.filter(proc=>proc.type==='renderer')
      const pid=frames.find(f=>f.frame===frame)?.processId ?? (renderers.length===1?renderers[0].id:null)
      assert.ok(renderers.some(proc=>proc.id===pid),'renderer identity unavailable')
      const bytes=Number(execFileSync('powershell.exe',['-NoProfile','-Command',`(Get-Process -Id ${pid}).WorkingSet64`],{encoding:'utf8'}))
      assert.ok(bytes>0)
      const m=await metrics()
      return {working:mib(bytes),heap:mib(m.JSHeapUsedSize),listeners:m.JSEventListeners}
    }
    if(live)await p.route(service.url+'/blank',route=>route.fulfill({contentType:'text/html',body:'<!doctype html><link rel="icon" href="data:,">'}))
    await p.goto(service.url+'/blank'); await settle(30000)
    const blank=await memory()
    await p.goto(service.url);await p.waitForSelector('[data-skill=basic]:enabled');await settle(30000)
    const battle=await memory()
    const delta=+(battle.working-blank.working).toFixed(2)
    rows.push(delta)
    console.log(b.version(),{round,blank,battle,delta})
    if(round===1){
      const resources=await p.evaluate(()=>performance.getEntriesByType('resource').map(r=>[new URL(r.name).pathname,r.decodedBodySize]))
      console.log('cold resources',resources)
      let paints=0,requests=0
      await cdp.send('LayerTree.enable');cdp.on('LayerTree.layerPainted',()=>paints++)
      p.on('request',()=>requests++)
      const before=await metrics()
      await settle(60000)
      const after=await metrics()
      const idle={paints,requests,animations:await p.evaluate(()=>document.getAnimations().length),layouts:after.LayoutCount-before.LayoutCount}
      console.log('60s idle',idle)
      assert.equal(requests,0);assert.equal(idle.animations,0)
      const count=async()=>{
        // Allow dialog close events and short CSS animations to retire before both GCs.
        await settle(1200)
        await cdp.send('HeapProfiler.collectGarbage')
        const m=await metrics()
        return {nodes:m.Nodes,listeners:m.JSEventListeners,heap:mib(m.JSHeapUsedSize)}
      }
      const switchView=async()=>{
        await p.keyboard.press('c');await p.locator(live?'.character .readout':'.bio').waitFor()
        if(live)await p.evaluate(async()=>{
          const shown=Array.from(document.querySelectorAll('.artwork img,.strip img')).filter(img=>img.getBoundingClientRect().x<innerWidth)
          await Promise.all(shown.map(img=>img.decode()))
        })
        await p.keyboard.press('Escape');await p.locator('dialog').waitFor({state:'detached'})
      }
      await switchView();const start=await count()
      for(let i=0;i<20;i++)await switchView()
      const end=await count()
      console.log('20 party-detail cycles',start,end)
      assert.equal(end.listeners,start.listeners)
    }
    console.log(issues)
    assert.ok(Object.values(issues).every(items=>!items.length))
  } finally {await b.close()}
}
try {
  for(let i=1;i<=3;i++) await sample(i)
  const median=rows.toSorted((a,b)=>a-b)[1]
  console.log({medianMiB:median});assert.ok(median<=100)
} finally {await service.close()}
