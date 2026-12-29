import { chromium } from 'playwright-core'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { matcher } from './mock/match.ts'

if (process.env.PI_SCRATCH_DIR) process.env.TMP=process.env.TEMP=process.env.PI_SCRATCH_DIR
const {cases} = JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8'))
// Synthetic transport only: exercise the default model-4 request with the
// synthetic battle fixture. Real model data is verified separately in live.mjs.
const fixturePin='4'+cases.find(c=>c.case==='options').response.pin.slice(1)
const find = matcher(cases.map(c=>{
  if(c.case==='options')return {...c,body:{model:4},response:{...c.response,pin:fixturePin}}
  if(!['opening','step','inspect'].includes(c.case))return c
  const response=structuredClone(c.response)
  if(response.stage){response.stage.goal='clear';response.result.rule='击败全部目标 · 合计 ≤ 29 轮'}
  return {...c,body:{...c.body,pin:fixturePin,goal:'clear'},response}
}))
export const browser = () => chromium.launch({channel:process.env.CHROME_CHANNEL || 'chrome',args:['--disable-features=SpareRendererForSitePerProcess']})
export async function isolated(b,url,width,height) {
  const local=new URL(url)
  assert.equal(local.hostname,'127.0.0.1')
  const p=await b.newPage({viewport:{width,height},hasTouch:width<=500,deviceScaleFactor:1,serviceWorkers:'block'})
  const issues={console:[],external:[],failed:[],errors:[]}
  p.setDefaultTimeout(4500)
  await p.route('**/*',route=>{
    const u=new URL(route.request().url())
    if(u.origin!==local.origin){issues.external.push(u.host);return route.abort()}
    return route.continue()
  })
  p.on('websocket',ws=>{if(new URL(ws.url()).host!==local.host)issues.external.push('websocket')})
  p.on('console',m=>{if(m.type()==='error')issues.console.push(m.text())})
  p.on('pageerror',e=>issues.errors.push(e.message))
  p.on('requestfailed',r=>issues.failed.push(new URL(r.url()).pathname))
  return {p,issues}
}
// Test-only server. No proxy and no filesystem path derived from arbitrary URL input.
export async function production() {
  const control={refuse:false,delay:0,requests:[]}
  const server=createServer(async(req,res)=>{
    const url=req.url
    res.setHeader('Cache-Control','no-store')
    if(url==='/blank'){res.setHeader('Content-Type','text/html');return res.end('<!doctype html><link rel="icon" href="data:,">')}
    // Deliberately omit local archive content in the isolated HTTP fixture.
    if(url==='/dossier/index.json'){res.setHeader('Content-Type','application/json');return res.end('{}')}
    if(url==='/avatar-cache.json' || url==='/enemy-icons.json') {
      res.setHeader('Content-Type','application/json');return res.end('{"items":{}}')
    }
    if(req.method==='POST') {
      let raw='';for await(const chunk of req) raw+=chunk
      const sample=find(req.method,url,JSON.parse(raw))
      control.requests.push(sample?.case || 'unknown')
      if(control.delay) await new Promise(resolve=>setTimeout(resolve,control.delay))
      if(control.refuse){res.writeHead(503);return res.end('unavailable')}
      res.writeHead(sample?.status ?? 404,{'Content-Type':'application/json'})
      return res.end(JSON.stringify(sample?.response ?? {error:'no sample'}))
    }
    const file=url==='/'?'/index.html':url
    if(file==='/index.html'||/^\/assets\/[\w-]+\.(css|svg|js)$/.test(file)) {
      const type={html:'text/html',css:'text/css',js:'text/javascript',svg:'image/svg+xml'}[file.split('.').pop()]
      res.setHeader('Content-Type',type+'; charset=utf-8')
      return res.end(readFileSync('dist'+file))
    }
    res.writeHead(404);res.end()
  })
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve))
  return {url:`http://127.0.0.1:${server.address().port}`,control,close:()=>server.close()}
}
