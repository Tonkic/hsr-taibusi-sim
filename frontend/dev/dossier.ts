import { readFile, lstat } from 'node:fs/promises'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import type { Connect } from 'vite'
import { localRequest } from './bridge.ts'
import { archive } from '../src/api/schema.ts'

const cache=resolve('../data/dossier-cache')
const json=async(path:string)=>JSON.parse(await readFile(path,'utf8'))
const digest=/^[a-f0-9]{64}$/
const crops=new Map(['sky','deck','dossier-icons'].map(name=>[`/dossier/${name}.webp`,resolve(`../ui/${name}.webp`)]))
// Static, explicitly sourced wiki references only. Never fetch URLs while browsing.
const relicDir=resolve('dev/relics.local')
const wikiImage=/^https:\/\/(?:act-upload|uploadstatic)\.mihoyo\.com\/sr-wiki\/(?:[\w-]+\/){4}[\w-]+\.png$/
function rows(values:unknown,limit:number):number[][] {
  if (!Array.isArray(values)) return []
  return values.slice(0,limit).map(row=>Array.isArray(row)&&row.every(Number.isFinite)?row:[])
}

// Expose only public guide fields, never arbitrary repository files, URLs or account data.
async function manifest(){
  const {active:release}=await json(resolve('../data/current.json'))
  if (typeof release!=='string'||!digest.test(release)) throw Error('Invalid release')
  const table=(name:string)=>json(resolve('../data/releases',release,name+'.json'))
  const {sources}=await table('snapshot')
  const {sha,tree,repository}=sources.starrailres
  if (repository!=='Mar-7th/StarRailRes'||!(/^[a-f0-9]{40}$/).test(sha)) throw Error('Invalid source')
  async function artwork(prefix:string) {
    const index=await json(resolve(cache,`${prefix}${sha}.json`)).catch(()=>null)
    return index?.revision===sha && index.tree===tree && index.repository===repository && index.schema===1 ? index.items : {}
  }
  const [people,cones,sets,pieces,growth,coneGrowth,ranks,skills,traces,souls,main,sub,images,cards]=await Promise.all([
    table('characters'),table('light_cones'),table('sets'),table('relics'),table('character_promotions'),table('light_cone_promotions'),
    table('light_cone_ranks'),table('character_skills'),table('character_skill_trees'),table('character_ranks'),
    table('relic_main_affixes'),table('relic_sub_affixes'),artwork(''),artwork('cones-')])
  const files=new Set<string>()
  const wiki=await json(resolve(relicDir,'index.json')).catch(()=>null)
  const icons=new Set<string>()
  function relicArt(setId:string,slot:string,name:string){
    if(wiki?.source!=='MiHoYoSRWiki'||wiki.release!==release)return
    const row=wiki.items?.[`${setId}:${slot}`]
    if(!row||row.set!==sets[setId].name_zh||row.slot!==slot||row.name!==name)return
    if(!Number.isSafeInteger(row.page)||row.page<=0||typeof row.url!=='string'||!wikiImage.test(row.url))return
    if(typeof row.sha256!=='string'||!digest.test(row.sha256))return
    icons.add(row.sha256)
    return row.sha256 as string
  }
  function art(hash:unknown){
    if(typeof hash==='string' && digest.test(hash)){files.add(hash);return hash}
  }
  type Growth={affix_id:string;property:string;base:number;step:number}
  function affixes(groups:Record<string,{affixes:Record<string,Growth>}>) {
    return Object.fromEntries(Object.entries(groups).map(([id,group])=>[id,
      Object.values(group.affixes).map(({affix_id,property,base,step})=>({id:Number(affix_id),property,base,step}))]))
  }
  const data={release,mainAffixes:affixes(main),subAffixes:affixes(sub),
    characters:Object.keys(people).map(id=>{
      const {name,path,rarity,element,skill_trees,ranks,tag}=people[id]
      const item=images[id]
      const image=item?.name===name && item.file===`image/character_portrait/${id}.png`?item:null
      const {hp,atk,def,spd,crit_rate,crit_dmg}=growth[id].values[0]
      const display=name==='{NICKNAME}'?`开拓者 · ${tag.startsWith('playerboy')?'穹':'星'}`:name
      return {id,name:display,path,rarity,element,art:art(image?.sha256),
        base:{hp:hp.base,atk:atk.base,def:def.base,spd:spd.base,crit_rate:crit_rate.base,crit_dmg:crit_dmg.base},
        traces:skill_trees.filter((key:string)=>key.slice(0,-3)===id).map((key:string)=>{
          const t=traces[key], skill=skills[t.level_up_skills[0]?.id]
          return {id:key,point:Number(t.anchor.slice(5)),name:t.name||skill?.name||'行迹',kind:skill?.type_text??'',effect:skill?.effect_text??'',
            level:t.max_level,links:t.pre_points,props:t.levels.at(-1).properties,params:rows(t.params,t.max_level),
            requirements:t.levels.map(({level,promotion}:{level?:number;promotion?:number})=>({level,promotion})),
            skills:t.level_up_skills.flatMap(({id}:{id:string})=>{
              const row=skills[id]
              return row?[{id:String(id),name:row.name??'',kind:row.type_text??'',effect:row.effect_text??'',element:row.element??'',params:rows(row.params,t.max_level)}]:[]
            })}
        }),
        souls:ranks.filter((key:string)=>key.slice(0,-2)===id).map((key:string)=>({name:souls[key].name,rank:souls[key].rank,description:image?.effects?.[key]??''}))}
    }),
    cones:Object.keys(cones).map(id=>{
      const {name,path,rarity}=cones[id], {hp,atk,def}=coneGrowth[id].values[0]
      const item=cards[id]
      const image=item?.name===name && item.file===`image/light_cone_portrait/${id}.png`?item:null
      return {id,name,path,rarity,art:art(image?.sha256),thumb:art(image?.thumbnail),skill:ranks[id].skill,ranks:ranks[id].properties,
        base:{hp:hp.base,atk:atk.base,def:def.base}}
    }),
    sets:Object.keys(sets).map(id=>({id,name:sets[id].name_zh,kind:sets[id].kind,bonuses:sets[id].properties,
      params:rows(sets[id].properties.map((_:unknown,i:number)=>sets[id].nanoka_effects?.[(i+1)*2]?.parameters),2),
      pieces:Object.keys(pieces).filter(key=>pieces[key].set_id===id).map(key=>{
        const p=pieces[key]
        if(!main[p.main_affix_id]||!sub[p.sub_affix_id])throw Error('Unknown relic affix group')
        return {id:key,slot:p.type,name:p.name,rarity:p.rarity,art:relicArt(id,p.type,p.name),
          mainGroup:p.main_affix_id,subGroup:p.sub_affix_id,maxLevel:p.max_level}
      })}))}
  if(!archive(data)) throw Error('Invalid archive')
  return {body:JSON.stringify(data),files,icons}
}

export function dossier():Connect.NextHandleFunction {
  let allowed=new Set<string>(),relics=new Set<string>()
  return (req,res,next)=>{
    const path=req.url??''
    if (!path.startsWith('/dossier/')) return next()
    const fail=(status:number)=>{res.writeHead(status);res.end()}
    if(req.method!=='GET'||!localRequest(req))return fail(403)
    res.setHeader('Cross-Origin-Resource-Policy','same-origin')
    res.setHeader('X-Content-Type-Options','nosniff')
    if(path==='/dossier/index.json'){
      void manifest().then(({body,files,icons})=>{
        allowed=files;relics=icons
        res.writeHead(200,{'Content-Type':'application/json','Cache-Control':'no-store'});res.end(body)
      }).catch(()=>fail(503))
      return
    }
    const png=/^\/dossier\/relic\/([a-f0-9]{64})\.png$/.exec(path)?.[1]
    const hash=png??/^\/dossier\/([a-f0-9]{64})\.webp$/.exec(path)?.[1]
    if(hash && !(png?relics:allowed).has(hash))return fail(404)
    const file=hash?resolve(png?relicDir:cache,hash+(png?'.png':'.webp')):crops.get(path)
    if(!file)return fail(404)
    void lstat(file).then(async stat=>{
      if (!stat.isFile() || stat.size>2097152) return fail(404)
      const bytes=await readFile(file)
      if (hash && createHash('sha256').update(bytes).digest('hex')!==hash) return fail(404)
      if(png ? bytes.toString('hex',0,8)!=='89504e470d0a1a0a' : bytes.toString('ascii',0,4)!=='RIFF'||bytes.toString('ascii',8,12)!=='WEBP')return fail(404)
      res.writeHead(200,{'Content-Type':png?'image/png':'image/webp','Cache-Control':'private,max-age=86400'});res.end(bytes)
    }).catch(()=>fail(404))
  }
}
