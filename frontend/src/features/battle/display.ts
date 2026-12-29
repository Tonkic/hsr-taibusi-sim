import type { State } from '../../api/schema.ts'

export const number = (n:number, digits=2) => n.toLocaleString('zh-CN',{maximumFractionDigits:digits})
export const ratio = (n:number, cap:number) => Math.max(0,Math.min(100,cap > 0 ? n/cap*100 : 0))+'%'
export const elements:Record<string,string> = {Wind:'风', Ice:'冰', Physical:'物理', Thunder:'雷', Quantum:'量子', Imaginary:'虚数', Fire:'火'}
export function queue(s:State) {
  return [...s.party.map(p=>({enemy:false,lookup:p.id,name:p.name,now:p.id===s.active,eta:p.eta})),
    ...s.enemies.map(e=>({enemy:true,lookup:e.name,name:e.key.toUpperCase(),now:false,eta:e.eta}))]
    .filter(entry=>entry.eta!=null).sort((a,b)=>Number(b.now)-Number(a.now) || a.eta!-b.eta!)
}
