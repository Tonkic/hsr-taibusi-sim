import type { IncomingMessage, ServerResponse } from 'node:http'
import type { Connect } from 'vite'

const backend='http://127.0.0.1:18765'
const paths=new Set(['/lab/options','/lab/run','/lab/axis','/lab/plan','/lab/allocate',
  '/combat/data','/guides/list','/guides/apply',
  '/catalog','/inventory','/panel','/score','/run','/optimize',
  '/data/status','/data/check','/data/stage','/data/apply','/data/rollback','/data/avatars',
  '/data/dossier','/data/cones','/data/endgame','/data/enemy-icons','/data/stock-list','/data/stock-preview'])
const presets=new Set(['/duo','/multihit','/lab-stars.json','/lab-zero.json'])
const limit=8*1024*1024

export function localRequest(req:IncomingMessage) {
  const port=req.socket.localPort
  if (port!==15173 && port!==15174 && port!==15175) return false
  const host=`127.0.0.1:${port}`
  const origin=req.headers.origin
  return req.headers.host===host && (origin===`http://${host}` || (req.method==='GET' && origin===undefined)) &&
    (!req.headers['sec-fetch-site'] || ['same-origin','none'].includes(req.headers['sec-fetch-site']))
}

// Do not forward user-controlled hosts, cookies, redirects, query strings or arbitrary routes.
async function forward(req:IncomingMessage,res:ServerResponse,path:string) {
  res.setHeader('Cache-Control','no-store')
  function reject(status:number) { res.writeHead(status); res.end() }
  const get=presets.has(path)
  if (!get&&!paths.has(path)) return reject(404)
  if (req.method!==(get?'GET':'POST') || !localRequest(req)) return reject(403)
  if (!get&&req.headers['content-type']?.split(';')[0].trim()!=='application/json') return reject(400)
  const chunks:Buffer[]=[]
  const maxBytes=path.startsWith('/data/')?4096:limit
  let count=0
  if (Number(req.headers['content-length'])>maxBytes) return reject(413)
  for await (const chunk of req) {
    count+=chunk.length
    if (count>maxBytes) return reject(413)
    chunks.push(chunk)
  }
  if (get?count!==0:!count) return reject(413)
  const controller=new AbortController()
  res.once('close',()=>controller.abort())
  const response=await fetch(backend+path,{method:req.method,redirect:'error',signal:controller.signal,
    headers:{Origin:backend,'Content-Type':'application/json'},body:get?undefined:Buffer.concat(chunks)})
  const result=await response.text()
  res.writeHead(response.status,{'Content-Type':response.headers.get('content-type') ?? 'text/plain'})
  res.end(result)
}
export const bridge:Connect.NextHandleFunction=(req,res,next)=>{
  if (!req.url || (!paths.has(req.url) && !presets.has(req.url) && !req.url.startsWith('/lab/') && !req.url.startsWith('/data/'))) return next()
  void forward(req,res,req.url).catch(()=>{
    if (res.headersSent || res.destroyed) return
    res.writeHead(503,{'Content-Type':'application/json'})
    res.end(JSON.stringify({error:'无法连接本机 Rust 服务，请检查 18765 端口后重试。'}))
  })
}
