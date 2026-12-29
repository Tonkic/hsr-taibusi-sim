import type {Archive,Build,Member,RelicSet} from '../../api/schema.ts'
import {number} from '../battle/display.ts'
import {slots} from '../dossier/labels.ts'

export type Item=NonNullable<Member['loadout']>['relics'][number]
type Piece=RelicSet['pieces'][number]
type Growth=Archive['mainAffixes'][string][number]
export type Candidate={key:string;set:RelicSet;piece:Piece;owner?:Member;item?:Item;custom?:boolean}
export type Filters={query:string;source:''|'team'|'guide';main:string}
// Original references stay read-only. Only custom trials store their own item snapshot.
export type Choice=string|{key:string;item:Item}|null
type Changes=Partial<Record<string,Choice>>
export type Fitting={changes:Changes;undo:Changes[]}
export type Settings=Pick<Build,'eidolon'|'cone'>
export type Book={drafts:Record<string,Fitting>;filters:Record<string,Filters>;settings:Record<string,Settings>}
export const draftId=(team:Member[],id:string)=>`${team.map(m=>m.id).join(',')}:${id}`
export const emptyFit=():Fitting=>({changes:{},undo:[]})
export const clearFilters=():Filters=>({query:'',source:'',main:''})
export function candidates(sets:RelicSet[],team:Member[]){
  const index=new Map<string,{set:RelicSet;piece:Piece}>()
  const samples:Candidate[]=[]
  for(const set of sets){
    const best=new Map<string,Piece>()
    for(const piece of set.pieces){
      index.set(piece.id,{set,piece})
      if((best.get(piece.slot)?.rarity??0)<piece.rarity)best.set(piece.slot,piece)
    }
    for(const piece of best.values())samples.push({key:`guide:${piece.id}`,set,piece})
  }
  const worn:Candidate[]=team.flatMap(owner=>(owner.loadout?.relics??[]).flatMap((item,i)=>{
    const match=index.get(item.id)
    return match?[{...match,key:`team:${owner.id}:${i}:${item.id}`,item,owner}]:[]
  }))
  return [...worn,...samples]
}
export function outfit(pool:Candidate[],actor:string,changes:Changes){
  return Object.keys(slots).flatMap(slot=>{
    const choice=changes[slot]
    const key=typeof choice==='object'&&choice?choice.key:choice
    const entry=pool.find(c=>c.piece.slot===slot&&(key===undefined?c.owner?.id===actor:c.key===key))
    if(!entry)return []
    if(choice&&typeof choice==='object')return [{...entry,item:choice.item,custom:true}]
    return [entry]
  })
}
export function change(fit:Fitting,slot:string,key:Choice,original?:Candidate):Fitting{
  const changes={...fit.changes}
  if(key===(original?.key??null))delete changes[slot]
  else changes[slot]=key
  return {changes,undo:[...fit.undo,fit.changes]}
}
export function undo(fit:Fitting):Fitting{
  return {changes:fit.undo.at(-1)??fit.changes,undo:fit.undo.slice(0,-1)}
}
export function mains(data:Archive,c:Candidate){
  const group=data.mainAffixes[c.piece.mainGroup]??[]
  return c.item?group.filter(a=>a.id===Number(c.item!.main)):group
}
export function value(property:string,n:number){
  return property.endsWith('Delta')?number(n,1):number(n*100,1)+'%'
}
function stat(a:Growth|undefined,count:number,step:number,hits?:number){
  if(!a)return {property:'未知词条',text:'—'}
  const raw=a.base*count+a.step*step
  return {property:a.property,text:value(a.property,raw),raw,hits}
}
export function details(data:Archive,c:Candidate){
  const {item,piece}=c
  if(!item)return []
  const group=data.subAffixes[piece.subGroup]??[]
  const subs=item.subs.map(s=>{
    // count includes the first roll; step is the accumulated quality tier, not a hit count.
    const affix=group.find(a=>a.id===Number(s.id))
    if(s.display!=null&&affix)return {property:affix.property,raw:s.display,text:value(affix.property,s.display),hits:undefined}
    const hits=s.count!=null&&Number.isSafeInteger(s.count)&&s.count>=1?s.count-1:undefined
    return stat(affix,s.count??0,s.step??0,hits)
  })
  return [stat(mains(data,c)[0],1,item.level),...subs]
}
export function compare(data:Archive,current:Candidate,candidate:Candidate){
  const left=details(data,current),right=details(data,candidate)
  const properties=new Set([...left,...right].map(a=>a.property))
  return [...properties].map(property=>{
    const before=left.find(a=>a.property===property),after=right.find(a=>a.property===property)
    const delta=before?.raw!=null&&after?.raw!=null?after.raw-before.raw:undefined
    return {property,before:before?.text??'—',after:after?.text??'—',beforeHits:before?.hits,afterHits:after?.hits,delta}
  })
}
