import {ApiError} from '../../api/client.ts'
import type {Config,Plan,PlanBody,Edited,EditBody,Run,PickUnit} from '../../api/schema.ts'
import {checked,type Session} from '../../app/session.ts'

export type Position=Pick<Session,'config'|'lines'|'node'> & {tape?:Session}
export type Adopt=(candidate:Position)=>void
export const sides=['上半','下半','第三队']
export const budgets={fast:'快速',balanced:'均衡',deep:'深入'}
export const outcome:Record<string,string>={playing:'进行中',win:'胜利',loss:'战败',exhausted:'行动耗尽',timeout:'到达时限'}
export function rosterName(s:Session,id:string){
  const name=s.options.roster[id]?.[0]?.name
  return name==='{NICKNAME}'?`开拓者 · ${+id%2?'穹':'星'}`:name||id
}
export const position=(s:Session):Position=>({config:s.config,lines:s.lines,node:s.node})
export function checkpoint(config:Config,node=0):Position{return {config,lines:config.teams.map(()=>[]),node:Math.min(node,config.teams.length-1)}}
export function planCandidate(s:Session,body:PlanBody,value:Plan):Position {
  const {lines:prefix,...base}=body
  const {lines,teams,search}=value
  if(!search.verified || teams.length!==s.config.teams.length || lines.length!==teams.length)throw new ApiError('候选轴未通过复算')
  const picks=teams.map(team=>team.map(p=>({id:p.id,variant:p.variant??0})))
  const ids=picks.flat().map(p=>p.id)
  if(new Set(ids).size!==ids.length || ids.some(id=>!s.options.roster[id]||!body.pool?.includes(id)) ||
    (!body.auto && picks.some((team,i)=>team.length!==body.teams?.[i]?.length||team.some((p,j)=>{
      const expected=body.teams?.[i][j];return expected?.id!==p.id||(expected.variant??0)!==p.variant
    }))) || prefix.some((line,i)=>line.some((c,j)=>c!==lines[i]?.[j])))throw new ApiError('候选队伍或保留的行动前缀不一致')
  const config={...base,teams:picks}
  checked(s.options,config,value,lines)
  return {config,lines,node:s.node}
}
export function editCandidate(s:Session,body:EditBody,value:Edited):Position {
  const {lines,state}=value,{index,node,command}=body.edit
  if(lines.length!==s.lines.length||s.lines.some((line,i)=>i===node?line.slice(0,index).some((c,j)=>c!==lines[i][j]):
    line.length!==lines[i].length||line.some((c,j)=>c!==lines[i][j])) || (command && lines[node][index]!==command) ||
    state.side!==s.run.states[node].side || state.commands.length!==lines[node].length || state.commands.some((c,j)=>c!==lines[node][j]))
    throw new ApiError('改轴预览与原队伍或指定步骤不一致')
  return {config:s.config,lines,node}
}
export function remap(s:Session,sideIds:number[]):PickUnit[][] {
  const preserved=sideIds.map(side=>s.config.teams[s.run.states.findIndex(x=>x.side===side)])
  const used=new Set(preserved.flatMap(t=>t?.map(p=>p.id)??[]))
  return sideIds.map((side,i)=>preserved[i]??s.options.starTeams[side].filter(id=>!used.has(id)).map(id=>({id})))
}
export function describeCommand(code:string,s:Session){
  if(code==='wait')return '暂不释放终结技'
  const [id,kind,target]=code.split(':')
  const label:Record<string,string>={basic:'普攻',basic1:'强化Ⅰ',basic2:'强化Ⅱ',basic3:'强化Ⅲ',skill:'战技',ult:'终结技'}
  return `${rosterName(s,id)} · ${label[kind]??kind} → ${target==='*'?'全体':rosterName(s,target).replace(/^e/,'E')}`
}
export function saveJson(name:string,data:unknown){
  const link=document.createElement('a')
  link.href=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}));link.download=name
  link.click();setTimeout(()=>URL.revokeObjectURL(link.href),1000)
}
export function exportRun({config,lines}:Position){
  saveJson(`star-lab-${config.period}-${config.floor}-${config.seed}.json`,{format:'star-lab-1',request:{...config,lines}})
}
export const summary=(r:Run['result'])=>`${r.passed?'达成目标':r.complete?'未达目标':'尚未结束'} · ${r.gold} 金 · ${r.cycles} 轮 · ${r.fallen} 减员 · ${r.score} 分`
