import {guards,type Build,type Config,type Value} from '../../api/schema.ts'
import {ApiError} from '../../api/client.ts'
import type {Session} from '../../app/session.ts'
import {checkpoint} from '../axis/planning.ts'
import {buildFor} from './loadout.ts'
const {shape,dict,text,list,num,maybe,bool,relic}=guards
const cone=shape({id:text,level:num,rank:num})
const build=shape({id:text,eidolon:maybe(num),cone:maybe(cone),relics:maybe(list(relic))})
const entry={owner:maybe(text),slot:maybe(text),locked:maybe(bool),conflict:maybe(bool),unidentified_owner:maybe(bool)}
export const inventory=shape({cones_only:maybe(bool),source:text,characters:dict(build),relics:list(shape({...entry,item:relic})),cones:list(shape({...entry,item:cone})),issues:list(text),issue_count:num})
export const files=shape({files:list(shape({key:text,date:text,bytes:num,source:text}))})
export const preview=shape({version:text,stock:inventory})
export const scores=shape({source:text,weights:dict(num),pieces:list(shape({score:num,main:text,slot:text,set:text,sub_score:num,main_score:num,speed:num,crit:num,next_gain:num,next_level:num,useful:num,capped:bool}))})
export const optimized=shape({evaluated:num,objective:text,results:list(shape({indexes:list(num),cone_index:maybe(num),speed:num,score:num,crit:num,sets:dict(num),warnings:list(text),lift:maybe(num),valid:maybe(bool)})),search:shape({trimmed:bool,total:text,checked:num})})
export const guideTeam=shape({release:text,digest:text,members:list(shape({id:text,config:text,branch:num,combinations:list(shape({sets:dict(num)})),equipment:maybe(shape({indexes:list(num),coneIndex:num}))})),allocation:maybe(shape({worn:dict(build),gold:num,staticOnly:bool}))})
const look={gold:num,score:num,style:text,worn:dict(build),members:list(shape({id:text,cone:num,relics:list(num),speed:num,regen:num,name:text,unknown:bool,sets:list(text)}))}
export const allocated=shape({best:num,ids:list(text),variants:list(shape({...look,alternatives:list(shape(look))}))})
export type Outfit=Value<typeof allocated>['variants'][number]['alternatives'][number]
export type Stock=Omit<Value<typeof inventory>,'characters'> & {release:string;baseSource?:string;characters:Record<string,Build>}
export function mergeStock(raw:Value<typeof inventory>,release:string,previous?:Stock):Stock{
  if(!raw.cones_only||!previous||previous.cones_only)return {...raw,release,characters:copies(raw.characters)}
  if(previous.release!==release)throw new ApiError('库存版本不同，无法合并')
  const baseSource=previous.baseSource??previous.source
  const characters=Object.fromEntries(Object.entries(previous.characters).map(([id,b])=>[id,{...b,cone:null}]))
  return {...previous,characters,cones:raw.cones,baseSource,source:`${raw.source}；角色与遗器：${baseSource}`}
}
export function copies(records:Record<string,Value<typeof build>>):Record<string,Build>{
  return Object.fromEntries(Object.entries(records).map(([id,r])=>{
    if(r.id!==id)throw new ApiError('库存角色与配装不一致')
    return [id,{id,level:80,training:'max',eidolon:r.eidolon??0,cone:r.cone??null,relics:r.relics??[]}]
  }))
}
export function inBattle(s:Session):Record<string,Build>{
  return Object.fromEntries(s.run.states.flatMap(({party})=>party.map(m=>[m.id,buildFor(party,m.id,[],{settings:{},drafts:{},filters:{}})])))
}
export function inventoryConfig(s:Session,worn:Record<string,Build>):Config{
  const teams=s.config.teams.map(t=>t.map(({id})=>({id}))),pool=teams.flat().map(p=>p.id)
  if(pool.some(id=>!worn[id]))throw new ApiError('缺少队员配装，请先调整编队')
  return {...s.config,auto:false,teams,pool,equipment:'inventory',eidolons:undefined,worn:Object.fromEntries(pool.map(id=>[id,worn[id]]))}
}
type Assigned={worn:Outfit['worn'];members:Pick<Outfit['members'][number],'id'|'cone'|'relics'>[]}
export function allocation(s:Session,stock:Stock,look:Assigned,borrow:boolean,unknown:boolean){
  const used=new Set<number>(),usedCones=new Set<number>(),ids=s.config.teams.flat().map(m=>m.id)
  const members=look.members.map(m=>m.id)
  if(members.length!==ids.length||ids.some(id=>!members.includes(id)))throw new ApiError('分配结果的队员不一致')
  const worn=copies(look.worn)
  for(const member of look.members){
    const {id,cone,relics}=member,gear=worn[id],c=stock.cones[cone]
    if(!gear||!c||usedCones.has(cone)||c.conflict||(c.unidentified_owner&&!unknown)||(!borrow&&c.owner&&c.owner!==id)||gear.cone?.id!==c.item.id||gear.cone?.rank!==c.item.rank||gear.cone?.level!==c.item.level)throw new ApiError('光锥序号或归属与分配不一致')
    usedCones.add(cone)
    if(relics.length!==6||gear.relics.length!==6)throw new ApiError('分配未覆盖六个部位')
    const remaining=[...gear.relics]
    for(const i of relics){
      const r=stock.relics[i]
      const match=r?remaining.findIndex(piece=>sameRelic(piece,r.item)):-1
      if(!r||used.has(i)||r.conflict||(r.unidentified_owner&&!unknown)||(!borrow&&r.owner&&r.owner!==id)||match<0)throw new ApiError('遗器序号或归属与分配不一致')
      remaining.splice(match,1)
      used.add(i)
    }
  }
  return checkpoint(inventoryConfig(s,worn),s.node)
}
export function optimizedCopy(stock:Stock,id:string,indexes:number[],borrow:boolean){
  if(indexes.length!==6||new Set(indexes).size!==6)throw new ApiError('配装结果的实物序号无效')
  return indexes.map(i=>{
    const r=stock.relics[i]
    if(!r||r.conflict||r.unidentified_owner||(!borrow&&r.owner&&r.owner!==id))throw new ApiError('遗器归属与借用设置不一致')
    return r.item
  })
}
function sameRelic(a:Build['relics'][number],b:Build['relics'][number]){
  return a.id===b.id && a.level===b.level && +a.main===+b.main && a.subs.length===b.subs.length && a.subs.every((s,i)=>{
    const t=b.subs[i];return +s.id===+t.id && s.count===t.count && s.step===t.step && s.display===t.display
  })
}
export function sampleStock(s:Session):Stock{
  const characters=inBattle(s),members=Object.values(characters)
  const source=(owner:string)=>({owner,slot:undefined,locked:undefined,conflict:undefined,unidentified_owner:undefined})
  return {release:s.config.pin.split(':')[1],cones_only:false,source:'本场模拟副本',characters,issues:[],issue_count:0,
    cones:members.flatMap(m=>m.cone?[{...source(m.id),item:m.cone}]:[]),
    relics:members.flatMap(m=>m.relics.map(item=>({...source(m.id),item})))}
}
