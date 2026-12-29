import type {Archive} from '../../api/schema.ts'
import type {Candidate,Item} from './fitting.ts'
import {label} from '../dossier/labels.ts'

type Line=Item['subs'][number]
type Affix=Archive['subAffixes'][string][number]
// The active five-star table has step_num=2 for all twelve substats.
export const maxStep=(line:Line)=>2*(line.count??0)
export const hits=(item:Item)=>item.subs.reduce((n,s)=>n+(s.count??1)-1,0)
export const optionName=(key:string)=>label(key)+(['HPAddedRatio','AttackAddedRatio','DefenceAddedRatio'].includes(key)?' %':'')
export function options(data:Archive,c:Candidate){
  return {main:data.mainAffixes[c.piece.mainGroup]??[],sub:data.subAffixes[c.piece.subGroup]??[]}
}
export function valid(data:Archive,c:Candidate,item:Item){
  const {main,sub}=options(data,c)
  const primary=main.find(a=>a.id===item.main)
  if(!primary||item.id!==c.piece.id||c.piece.rarity!==5||c.piece.maxLevel!==15||item.level!==15||item.subs.length!==4)return false
  const seen=new Set([primary.property])
  for(const line of item.subs){
    const a=sub.find(x=>x.id===line.id)
    if(!a||seen.has(a.property)||line.display!=null||line.count==null||line.step==null||!Number.isInteger(line.count)||line.count<1||!Number.isInteger(line.step)||line.step<0||line.step>maxStep(line))return false
    seen.add(a.property)
  }
  return hits(item)===4||hits(item)===5
}
// A labelled preview, never an assertion that a guide template has rolled stats.
export function preset(data:Archive,c:Candidate,preferred=''):Item|undefined{
  if(c.item&&valid(data,c,c.item))return c.item
  const {main,sub}=options(data,c)
  const primary=main.find(a=>a.property===preferred)??main[0]
  if(!primary)return
  const priority=['CriticalChanceBase','CriticalDamageBase','SpeedDelta','AttackAddedRatio','BreakDamageAddedRatioBase']
  const sorted=priority.flatMap(k=>sub.filter(a=>a.property===k)).concat(sub.filter(a=>!priority.includes(a.property)))
  const subs=sorted.filter(a=>a.property!==primary.property).slice(0,4).map(a=>({id:a.id,count:2,step:2}))
  const item={id:c.piece.id,main:primary.id,level:15,subs}
  return valid(data,c,item)?item:undefined
}
export function mainChoice(item:Item,main:Affix,sub:Affix[]){
  const free=sub.find(a=>a.property!==main.property&&!item.subs.some(line=>line.id===a.id))
  return {...item,main:main.id,subs:item.subs.map(line=>{
    if(!free||!sub.some(a=>a.id===line.id&&a.property===main.property))return line
    return {...line,id:free.id}
  })}
}
export function adjust(item:Item,index:number,mode:'hits'|'value',direction:-1|1){
  const line=item.subs[index]
  if(!line||line.count==null||line.step==null||line.display!=null)return item
  const next={...line,count:line.count,step:line.step}
  if(mode==='hits'){
    if(direction>0?hits(item)>=5:line.count<=1)return item
    next.count+=direction
    // Preserve the average tier as closely as the new integer step total permits.
    next.step=Math.round(line.step*next.count/line.count)
  }else{
    next.step+=direction
    if(next.step<0||next.step>maxStep(line))return item
  }
  return {...item,subs:item.subs.with(index,next)}
}
