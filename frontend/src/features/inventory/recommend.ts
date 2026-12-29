import type {Archive,GuidePreview} from '../../api/schema.ts'
import {slots} from '../dossier/labels.ts'
import type {Candidate,Fitting} from './fitting.ts'
import {options,preset,valid} from './tuning.ts'

// Replace only specified sets; an omitted ring keeps its prior draft or gear.
export function recommend(data:Archive,pool:Candidate[],fit:Fitting,plan:GuidePreview,index:number):Fitting {
  if(!plan.combinations[index])throw new Error('请选择攻略中的套装组合')
  const counts={...plan.combinations[index].sets}
  const changes:Fitting['changes']={...fit.changes}
  const priority=plan.build.substats.flat().map(row=>row.stat)
  for(const slot of Object.keys(slots)){
    const choice=pool.find(c=>!c.owner && c.piece.slot===slot && counts[c.set.id]>0)
    if(!choice)continue
    const {main,sub}=options(data,choice)
    const preferred=plan.build.mains[slot]?.flat().find(k=>main.some(m=>m.property===k))
    const item=preset(data,choice,preferred)
    if(!item)throw new Error(`${choice.piece.name}缺少合法词条`)
    const primary=main.find(m=>m.id===item.main)?.property
    const ordered=[...new Set([...priority,...item.subs.map(s=>sub.find(a=>a.id===s.id)?.property)])]
    const fields=ordered.flatMap(k=>sub.filter(a=>a.property===k && k!==primary)).slice(0,4)
    item.subs=fields.map(a=>({id:a.id,count:2,step:2}))
    if(!valid(data,choice,item))throw new Error('词条与模板不匹配，已保留原搭配')
    changes[slot]={key:choice.key,item}
    counts[choice.set.id]--
  }
  if(Object.values(counts).some(n=>n!==0))throw new Error('套装组合件数不匹配')
  return {changes,undo:[...fit.undo,fit.changes]}
}
