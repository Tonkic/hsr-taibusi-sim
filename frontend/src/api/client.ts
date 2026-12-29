import { imageMap } from '../media/index.ts'
import { archive, options, run, inspect, targets, type Archive, type TargetQuery, type RunBody, type InspectBody, type Options, type Config } from './schema.ts'
import { panelResult, type Build } from './schema.ts'
import {combat,guides,guidePreview,type Model,type GuideBook} from './schema.ts'
import {descriptions,planned,edited,type PlanBody,type EditBody} from './schema.ts'

export type Transport = (path:string, init:RequestInit) => Promise<Response>
const errors:Record<number,string> = {400:'请求格式不正确',403:'来源被拒绝，请从本机服务打开',409:'服务繁忙，请稍后重试',413:'请求内容过大',422:'配置或指令不合法',503:'本机服务暂不可用'}
export class ApiError extends Error {
  status:number
  constructor(message:string, status=0) {
    super(status ? `${status} · ${message}` : message)
    this.status = status
  }
}
export interface Demo {
  supports(body:RunBody):boolean
  failures:{label:string; body:RunBody}[]
  opening:Config
}
export class ApiClient {
  private send:Transport
  private timeout:number
  readonly demo?:Demo
  constructor(send:Transport=(path, init) => fetch(path, init), demo?:Demo, timeout=12000) {
    this.send = send
    this.timeout = timeout
    this.demo = demo
  }
  private async post<T>(path:string, body:unknown, valid:(value:unknown)=>value is T, signal?:AbortSignal, long=false) {
    // Searches may outlive the ordinary request timeout. Their owning view cancels them.
    const deadline = long && signal ? undefined : AbortSignal.timeout(this.timeout)
    const waiting = signal && deadline ? AbortSignal.any([signal,deadline]) : signal ?? deadline!
    const json = JSON.stringify(body, (_, v) => {
      if (typeof v === 'number' && !Number.isFinite(v)) throw new ApiError('请求含无效数字')
      return v
    })
    try {
      const response = await this.send(path, {method:body===undefined?'GET':'POST', headers:{'Content-Type':'application/json'}, body:json,
        mode:'same-origin', redirect:'error', signal:waiting})
      const data:unknown = await response.json().catch(() => null)
      waiting.throwIfAborted()
      if (response.status !== 200) {
        const message = data && typeof data==='object' && 'error' in data && typeof data.error==='string' ? data.error : ''
        throw new ApiError(message || errors[response.status] || '接口请求失败，请检查本机服务', response.status)
      }
      if (!valid(data)) throw new ApiError('响应不是有效的战斗数据，请核对服务版本')
      return data
    } catch (error) {
      if (error instanceof ApiError) throw error
      if (signal?.aborted) throw new ApiError('已取消等待')
      throw new ApiError(deadline?.aborted ? '等待超时，服务可能仍在计算' : '无法连接本机服务，请检查连接')
    }
  }
  targets(body:TargetQuery, signal?:AbortSignal) { return this.post('/lab/options', body, targets, signal) }
  async images(kind:'party'|'enemy',signal:AbortSignal) {
    const path=kind==='party'?'/avatar-cache.json':'/enemy-icons.json'
    try {
      const response=await fetch(path,{mode:'same-origin',redirect:'error',signal:AbortSignal.any([signal,AbortSignal.timeout(4000)])})
      return imageMap(response.ok?await response.json():null)
    } catch { return new Map<string,string>() }
  }
  private reference?:Archive
  async dossier(pin:string,signal:AbortSignal) {
    const release=pin.split(':')[1]
    if(this.reference?.release===release) return this.reference
    const response=await fetch('/dossier/index.json',{mode:'same-origin',redirect:'error',signal:AbortSignal.any([signal,AbortSignal.timeout(this.timeout)])})
    const data:unknown=response.ok?await response.json():null
    signal.throwIfAborted()
    if (!archive(data) || data.release!==release || !data.characters.length || !data.cones.length || !data.sets.length)
      throw new ApiError('本机资料未挂载或与本场版本不一致')
    const text=await this.preset('/assets/dossier-text.json',signal).catch(()=>null)
    signal.throwIfAborted()
    if(descriptions(text)){
      data.notes=text.notes
      for(const set of data.sets)set.templates=text.tiers
    }
    this.reference=data
    return data
  }
  async options(signal?:AbortSignal,model:Model=2) {
    const data=await this.post('/lab/options',model===2?{}:{model},options,signal)
    if(!data.pin.startsWith(`${model}:`))throw new ApiError('返回的战斗模型与请求不一致')
    return data
  }
  async combat(release:string,id:string,eidolon:number,signal:AbortSignal){
    const result=await this.post('/combat/data',{id,eidolon},combat,signal)
    if(result.release!==release||result.eidolon!==eidolon||!result.characters[id])throw new ApiError('角色资料与本场不一致')
    return result
  }
  private book?:GuideBook
  async guides(release:string,signal:AbortSignal){
    if(this.book?.release===release)return this.book
    const result=await this.post('/guides/list',{},guides,signal)
    if(result.release!==release)throw new ApiError('攻略与本场版本不一致')
    return this.book=result
  }
  async guide(book:GuideBook,id:string,eidolon:number,selection:{team:number}|{build:number},branch:number,signal:AbortSignal){
    const {release,digest}=book
    try{
      const result=await this.post('/guides/apply',{release,digest,id,eidolon,action:'preview',...selection,branch},guidePreview,signal)
      if(result.release!==release||result.digest!==digest||result.id!==id||result.branch!==branch)throw new ApiError('攻略已变化，请重新读取')
      return result
    }catch(e){if(this.book===book)this.book=undefined;throw e}
  }
  async panel(body:Build,signal?:AbortSignal) {
    const result=await this.post('/panel',body,panelResult,signal)
    if(result.id!==body.id) throw new ApiError('面板与所选角色不一致')
    return result
  }
  run(body:RunBody, signal?:AbortSignal) { return this.post('/lab/run', body, run, signal) }
  inspect(body:InspectBody, signal?:AbortSignal) { return this.post('/lab/axis', body, inspect, signal) }
  plan(body:PlanBody,signal:AbortSignal){return this.post('/lab/plan',body,planned,signal,true)}
  edit(body:EditBody,signal:AbortSignal){return this.post('/lab/axis',body,edited,signal,true)}
  preset(path:'/assets/dossier-text.json'|'/duo'|'/multihit'|'/lab-stars.json'|'/lab-zero.json',signal:AbortSignal){
    return this.post(path,undefined,(v):v is object=>!!v&&typeof v==='object',signal)
  }
  tool<T>(path:'/inventory'|'/score'|'/optimize'|'/lab/allocate'|'/run'|'/catalog'|'/guides/apply'|'/data/status'|'/data/stock-list'|'/data/stock-preview'|'/data/check'|'/data/stage'|'/data/apply'|'/data/rollback'|'/data/avatars'|'/data/dossier'|'/data/cones'|'/data/endgame'|'/data/enemy-icons',body:unknown,valid:(value:unknown)=>value is T,signal:AbortSignal){
    return this.post(path,body,valid,signal,true)
  }
  defaults(o:Options):Config {
    const stage = o.periods.find(p => p.mode === 'maze' && p.floors.length)
    if (!stage || !o.defaults.length || !o.pin) throw new ApiError('未提供默认关卡或队伍')
    if (this.demo && o.pin !== this.demo.opening.pin) throw new ApiError('样例与目录版本不一致')
    return {period:stage.id, floor:stage.floors[0], goal:'clear', seed:7,
      ...this.demo?.opening, pin:o.pin, teams:o.defaults.map(team => team.map(id => ({id})))}
  }
}
