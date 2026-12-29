import type {Archive,Build,Config,Member} from '../../api/schema.ts'
import {ApiError,type ApiClient} from '../../api/client.ts'
import type {Session} from '../../app/session.ts'
import {candidates,draftId,outfit,type Book,type Candidate} from './fitting.ts'

export interface Workshop {
  api:ApiClient
  session:Session
  apply:(config:Config,keys:string[])=>void
}

// Independent simulation copies, never scanner indices or real inventory identities.
export function buildFor(team:Member[],id:string,pool:Candidate[],book:Book):Build {
  const key=draftId(team,id), member=team.find(p=>p.id===id)
  const settings=book.settings[key],changes=book.drafts[key]?.changes??{}
  const original=member?.loadout
  if(member && !original) throw new ApiError(`${member.name}缺少原始配装，无法还原`)
  const relics=Object.keys(changes).length ? outfit(pool,id,changes).map(c=>{
    if(!c.item)throw new ApiError(`${c.piece.name}缺少词条，请先完成试穿`)
    return c.item
  }) : original?.relics??[]
  if(Object.keys(changes).length){
    const known=pool.filter(c=>c.owner?.id===id)
    if(known.length!==(original?.relics.length??0) || Object.entries(changes).some(([slot,value])=>
      value!=null && !pool.some(c=>c.piece.slot===slot && c.key===(typeof value==='string'?value:value.key))))
      throw new ApiError('部分遗器无法匹配，请重新选择')
  }
  const cone=settings?settings.cone:original?.cone
  return {id,level:80,training:'max',eidolon:settings?.eidolon??member?.eidolon??0,
    cone:cone?{...cone}:null,
    relics:relics.map(r=>({...r,subs:r.subs.map(s=>({...s}))}))}
}

export function prepare(session:Session,data:Archive,book:Book,replace?:{slot:number;id:string}) {
  const worn:Record<string,Build>={},keys:string[]=[],names:string[]=[]
  const teams=session.run.states.map(({party},node)=>{
    const pool=candidates(data.sets,party)
    return party.map((p,i)=>{
      const id=replace && node===session.node && replace.slot===i ? replace.id : p.id
      if(worn[id])throw new ApiError('各队不能重复使用同一角色')
      const key=draftId(party,id)
      if(id!==p.id || book.settings[key] || Object.keys(book.drafts[key]?.changes??{}).length)
        names.push(data.characters.find(c=>c.id===id)?.name??id)
      keys.push(key)
      worn[id]=buildFor(party,id,pool,book)
      return {id}
    })
  })
  const config:Config={...session.config,teams,pool:teams.flat().map(p=>p.id),equipment:'inventory',worn}
  return {config,keys,names}
}
