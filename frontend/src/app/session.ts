import type { Config, Run, Options } from '../api/schema.ts'
import { ApiError } from '../api/client.ts'

// A cancelled read may still complete. Only the owner of the current ticket may publish.
export class Requests {
  private tickets = new Map<string, AbortController>()
  cancel(key:string) {
    this.tickets.get(key)?.abort()
    this.tickets.delete(key)
  }
  async latest<T>(key:string, read:(signal:AbortSignal)=>Promise<T>, commit:(value:T)=>void,
    fail:(message:string)=>void, finish:()=>void) {
    this.cancel(key)
    const ticket = new AbortController()
    this.tickets.set(key,ticket)
    const current = () => this.tickets.get(key) === ticket
    try {
      const value = await read(ticket.signal)
      if (current()) commit(value)
    } catch (e) {
      if (current()) fail(e instanceof ApiError ? e.message : '处理失败，请检查数据后重试')
    } finally {
      if (current()) { this.tickets.delete(key); finish() }
    }
  }
}
export interface Session {options:Options; config:Config; run:Run; lines:string[][]; node:number}
export function checked(options:Options, config:Config, run:Run, lines = config.teams.map(():string[] => [])):Session {
  if (run.stage.period !== String(config.period) || run.stage.seed !== config.seed || run.stage.floor !== config.floor || run.stage.goal!==config.goal ||
    run.stage.scope!==(config.scope??'both') || config.teams.length!==lines.length ||
    !run.states.length || run.states.length !== lines.length || run.states.some((s,i) =>
      s.party.length!==config.teams[i]?.length || s.party.some((p,j)=>p.id!==config.teams[i][j].id) ||
      !s.party.length || s.commands.length !== lines[i].length || s.commands.some((c,j) => c !== lines[i][j]))) {
    throw new ApiError('返回的关卡或行动轴不一致')
  }
  if(config.worn)for(const state of run.states)for(const member of state.party){
    const expected=config.worn[member.id], actual=member.loadout
    if(!expected || !actual || (member.eidolon??0)!==(expected.eidolon??0) || actual.cone?.id!==expected.cone?.id ||
      actual.cone?.level!==expected.cone?.level || actual.cone?.rank!==expected.cone?.rank ||
      actual.relics.length!==(expected.relics??[]).length || (expected.relics??[]).some(r=>!actual.relics.some(a=>
        a.id===r.id && Number(a.main)===Number(r.main) && a.level===r.level && a.subs.length===(r.subs??[]).length &&
        (r.subs??[]).every(s=>a.subs.some(t=>Number(s.id)===Number(t.id)&&s.display===t.display&&s.count===t.count&&s.step===t.step)))))
      throw new ApiError(`${member.name}返回的配装与提交不一致`)
  }
  return {options,config,run,lines,node:0}
}
export function append(session:Session, command:string) {
  const {config,lines,node,run} = session
  if (!run.states[node].choices.includes(command)) throw new ApiError('当前目标不可选')
  return {...config, lines:lines.map((line,i) => i === node ? [...line,command] : line)}
}
