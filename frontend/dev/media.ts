import { createHash } from 'node:crypto'
import { readFile, lstat } from 'node:fs/promises'
import { resolve } from 'node:path'
import type { Connect } from 'vite'
import { localRequest } from './bridge.ts'
import { officialUrl } from '../src/media/index.ts'

const cache=resolve('../data/avatar-cache')
const indexes=new Map([
  ['/avatar-cache.json',resolve(cache,'index.json')],
  ['/enemy-icons.json',resolve('../data/endgame/enemy-icons.json')]
])
async function official(path:string,enemy:boolean) {
  const entries:Record<string,{sha256:string;source:string}>=Object.create(null)
  try {
    const raw=JSON.parse(await readFile(path,'utf8'))
    for(const [key,item] of Object.entries(raw.items)) {
      if (!item || typeof item!=='object' || !('sha256' in item) || !('url' in item)) continue
      if (typeof item.sha256!=='string'||!(/^[a-f0-9]{64}$/).test(item.sha256)) continue
      if (!officialUrl(item.url)) continue
      if (enemy ? (!('source' in item) || item.source!=='HoYoWiki') : !/^\d+$/.test(key)) continue
      entries[key]={sha256:item.sha256,source:'HoYoWiki'}
    }
  } catch { /* Missing index: use the same text fallback as an empty cache. */ }
  return entries
}

// Only for loopback development/acceptance. Neither metadata nor binary assets enter dist.
export function media():Connect.NextHandleFunction {
  const allowed=new Set<string>()
  return (req,res,next)=>{
    const path=req.url ?? ''
    const index=indexes.get(path)
    if (!index && !path.startsWith('/avatars/')) return next()
    const fail=(code:number)=>{res.writeHead(code);res.end()}
    if(req.method!=='GET' || !localRequest(req)) return fail(403)
    res.setHeader('Cross-Origin-Resource-Policy','same-origin')
    res.setHeader('X-Content-Type-Options','nosniff')
    if (index) {
      void official(index,path==='/enemy-icons.json').then(items=>{
        for (const entry of Object.values(items)) allowed.add(entry.sha256)
        res.writeHead(200,{'Content-Type':'application/json','Cache-Control':'no-store'})
        res.end(JSON.stringify({items}))
      })
      return
    }
    const hash=/^\/avatars\/([a-f0-9]{64})\.png$/.exec(path)?.[1]
    if(!hash || !allowed.has(hash)) return fail(404)
    const file=resolve(cache,hash+'.png')
    void lstat(file).then(async stat=>{
      if (!stat.isFile() || stat.size>2*1024*1024) return fail(404)
      const bytes=await readFile(file)
      if (createHash('sha256').update(bytes).digest('hex')!==hash) return fail(404)
      const png=bytes.subarray(0,8).toString('hex')==='89504e470d0a1a0a'
      const webp=bytes.toString('ascii',0,4)==='RIFF' && bytes.toString('ascii',8,12)==='WEBP'
      if (!png&&!webp) return fail(404)
      res.writeHead(200,{'Content-Type':png?'image/png':'image/webp','Cache-Control':'private, max-age=86400, immutable'})
      res.end(bytes)
    }).catch(()=>fail(404))
  }
}
