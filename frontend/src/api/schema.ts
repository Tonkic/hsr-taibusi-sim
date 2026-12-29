// RC.4 shared runtime projections; older model responses omit mechanics.
const text = (v: unknown): v is string => typeof v === 'string'
const num = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v)
type Guard<T> = (v: unknown) => v is T
type Value<G> = G extends Guard<infer T> ? T : never
const list = <T>(g: Guard<T>) => (v: unknown): v is T[] => Array.isArray(v) && v.every(g)
const maybe = <T>(g: Guard<T>) => (v: unknown): v is T | null | undefined => v == null || g(v)
const record = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
const shape = <S extends Record<string, Guard<unknown>>>(fields: S) =>
  (v: unknown): v is { [K in keyof S]: Value<S[K]> } => record(v) && Object.entries(fields).every(([k, g]) => g(v[k]))

export const pin = (v:unknown): v is string => text(v) && /^[1234]:[0-9a-f]{64}:[0-9a-f]{64}$/.test(v)
export type Model=2|3|4
const bool = (v:unknown): v is boolean => typeof v==='boolean'
export const targets = shape({targets:list(shape({side:num,wave:num,target:num,name:text,hp:num}))})
const dict=<T>(guard:Guard<T>)=>(v:unknown):v is Record<string,T>=>record(v)&&Object.values(v).every(guard)
export const options = shape({pin,legacyPin:pin,defaults:list(list(text)),starTeams:list(list(text)),blessings:dict(list(list(text))),
  periods:list(shape({id:text,name:text,mode:text,floors:list(num),starFloors:list(num),live:bool})),
  roster:dict(list(shape({id:text,name:text,cone:text,gold:num,role:text,element:text})))})
const resourceInfo = maybe(shape({key:text, label:text, value:num, cap:num, summon:maybe(shape({name:text, speed:num, eta:maybe(num)}))}))
const mechanics=shape({gauge:text,points:num,phase:num,bank:num,charges:num,partner:maybe(text),mark:maybe(text),
  cooldown:num,companionEta:maybe(num),deadlineEta:maybe(num),shield:num,revived:bool,applause:num,
  elation:maybe(num),effectiveApplause:maybe(num),extraTurn:maybe(bool)})
export type Mechanics=Value<typeof mechanics>
const unit = {id:text, name:text, energy:num, hp:num, resourceInfo,mechanics:maybe(mechanics)}
const target = {key:text, name:text, hp:num, tough:num}
const affixId=(v:unknown):v is string|number=>num(v)||(text(v)&&/^\d+$/.test(v))
export type Roll={id:string|number;count?:number;step?:number;display?:number}
const roll=(v:unknown):v is Roll=>record(v)&&affixId(v.id)&&(num(v.display)||(num(v.count)&&num(v.step)))
const relic = shape({id:text,level:num,main:affixId,subs:list(roll)})
const loadout = shape({cone:maybe(shape({id:text,level:num,rank:num})),relics:list(relic)})
const panel = {atk:num,spd:num,crit_rate:num,crit_dmg:num}
export const panelResult=shape({id:text,name:text,hp:num,def:num,...panel,warnings:list(text)})
export type Panel=Value<typeof panelResult>
export interface Build {
  id:string; level:number; training:'max'; eidolon:number
  cone:{id:string;level:number;rank:number}|null
  relics:Value<typeof relic>[]
}
const member = shape({...unit, element:text, role:text, cone:text, current:num, energy_cap:num, eta:maybe(num),
  ...panel,def:num,effective:maybe(shape(panel)),eidolon:maybe(num),source:maybe(text),loadout:maybe(loadout),
  coverage:maybe(shape({missing:maybe(list(num)),levels:maybe(shape({basic:maybe(num),skill:maybe(num),ult:maybe(num),talent:maybe(num)}))}))})
const enemy = shape({...target, maximum:num, maxTough:num, level:num, weak:list(text), eta:maybe(num)})
const event = shape({step:num, av:num,wave:maybe(num), text, kind:text, amount:num, actor:maybe(text), targets:maybe(list(text)),
  hits:maybe((v:unknown): v is Record<string,number> => record(v) && Object.values(v).every(num))})
const clock = {av:num, sp:num, spCap:maybe(num),punchlines:maybe(num),effectivePunchlines:maybe(num),ahaEta:maybe(num),cycles:num, wave:num}
const state = shape({...clock, side:num, active:maybe(text), waves:num, party:list(member), enemies:list(enemy),
  damage:num, choices:list(text), commands:list(text), log:list(event), outcome:text})
const snapshot = shape({...clock, party:list(shape(unit)), enemies:list(shape(target))})
const result=shape({complete:bool,passed:bool,rule:text,cycles:num,fallen:num,score:num,gold:num,av:num,progress:num})
export const run = shape({stage:shape({model:num,scope:text,period:text,name:text,floor:num,seed:num,goal:text,env:text}),states:list(state),result})
export const inspect = shape({before:snapshot, after:snapshot, damage:num,
  choices:list(shape({command:text,label:text})), effects:list(shape({label:text,source:text,cause:text,target:text,kind:text,turns:num})),
  resourceChanges:list(shape({actor:text, key:text, label:text, event:text, before:num, after:num, cap:num, overflow:num, av:num}))})
export type Options = Value<typeof options>
export type Run = Value<typeof run>
export type State = Value<typeof state>
export type Member = Value<typeof member>
export type Inspection = Value<typeof inspect>
export type Target=Value<typeof targets>['targets'][number]
export interface TargetQuery {pin:string;period:string;floor:number;seed?:number;turbulence?:number;blessings?:Record<string,string>}
export type Budget='fast'|'balanced'|'deep'
export type PickUnit={id:string;variant?:number}
export interface Config extends TargetQuery {
  goal:string;seed:number;teams:PickUnit[][];scope?:string;side?:number;wave?:number;target?:number
  equipment?:'inventory'|'example';pool?:string[];worn?:Record<string,Build>;eidolons?:Record<string,number>
  auto?:boolean;cap?:number;budget?:Budget;countBy?:'item'|'copy'
}
export type RunBody = Omit<Config,'seed'> & {seed?:number;lines?:string[][]}
export type PlanBody=Omit<Config,'teams'> & {teams?:PickUnit[][];lines:string[][];auto:boolean;cap:number;budget:Budget}
export type EditBody=Config & {lines:string[][];edit:{mode:'insert'|'optimize'|'replace';command?:string;index:number;node:number;budget:Budget;continue:boolean}}
export type InspectBody = RunBody & {lines:string[][]; edit:{mode?:'inspect'; node:number; index:number}}

// Read-only, versioned projection of the local reference cache. Not part of /lab.
const hash=(v:unknown):v is string=>text(v) && /^[a-f0-9]{64}$/.test(v)
const props=list(shape({type:text,value:num}))
const baseStats={hp:num,atk:num,def:num}
const identity={id:text,name:text,path:text,rarity:num,art:maybe(hash)}
const traceSkill=shape({id:text,name:text,kind:text,effect:text,element:text,params:list(list(num))})
const trace=shape({id:text,name:text,point:num,level:num,kind:text,effect:text,links:list(text),props,
  requirements:list(shape({level:maybe(num),promotion:maybe(num)})),params:list(list(num)),skills:list(traceSkill)})
const profile=shape({...identity,element:text,base:shape({...baseStats,spd:num,crit_rate:num,crit_dmg:num}),
  traces:list(trace),souls:list(shape({rank:num,name:text,description:text}))})
const cone=shape({...identity,thumb:maybe(hash),base:shape(baseStats),skill:text,ranks:list(props)})
const affix=shape({id:num,property:text,base:num,step:num})
const groups=(v:unknown):v is Record<string,Value<typeof affix>[]>=>record(v)&&Object.values(v).every(list(affix))
const piece=shape({id:text,name:text,slot:text,rarity:num,mainGroup:text,subGroup:text,maxLevel:num,art:maybe(hash)})
const rawSet=shape({id:text,name:text,kind:text,bonuses:list(props),params:list(list(num)),pieces:list(piece)})
type TierText=typeof import('../features/dossier/setText.ts').tiers
const set:Guard<Value<typeof rawSet>&{templates?:TierText}>=rawSet
const rawArchive=shape({release:hash,characters:list(profile),cones:list(cone),sets:list(set),mainAffixes:groups,subAffixes:groups})
export const archive:Guard<Value<typeof rawArchive>&{notes?:Record<string,string>}>=rawArchive
const tier=(v:unknown):v is [number,string]=>Array.isArray(v)&&num(v[0])&&text(v[1])
export const descriptions=shape({notes:dict(text),tiers:list(dict(tier))})
export type Archive = Value<typeof archive>
export type Profile = Value<typeof profile>
export type Cone = Value<typeof cone>
export type RelicSet = Value<typeof set>

const resolved=shape({level:maybe(num),params:maybe(list(num)),rankBonus:num,appliedRanks:list(text),traceId:maybe(text)})
export const combat=shape({release:hash,eidolon:num,skills:dict(shape({name:text})),
  characters:dict(shape({resolved:dict(resolved),forms:dict(shape({skills:list(text)})),
    coverage:shape({models:list(num),missingEidolons:maybe(list(num))})}))})
const recommendation=shape({name:text,version:text,notes:list(text),subText:text,
  substats:list(list(shape({stat:text}))),
  cones:list(shape({id:text,rank:maybe(num)})),mains:dict(list(list(text))),
  panel:list(shape({stat:text,unit:text,value:num,condition:text,plus:bool})),gear:list(shape({conditions:list(text)}))})
export const guides=shape({release:hash,digest:hash,profiles:list(shape({ids:list(text),name:text,builds:list(recommendation)})),
  teams:list(shape({name:text,tier:text,notes:list(text),members:list(shape({profile:num,build:maybe(num),override:maybe(recommendation),config:text}))}))})
export const guidePreview=shape({release:hash,digest:hash,id:text,branch:num,build:recommendation,
  combinations:list(shape({sets:dict(num)}))})
export type GuideBook=Value<typeof guides>
export type GuidePreview=Value<typeof guidePreview>
export type Combat=Value<typeof combat>
export const replay=shape({format:text,request:shape({pin,period:text,floor:num,goal:text,seed:num,
  teams:list(list(shape({id:text}))),lines:list(list(text))})})

const search=shape({verified:bool,resultRank:list(num),expanded:num,engine:text,threads:num,elapsed:maybe(num),
  tiers:list(shape({gold:num,teams:maybe(num),refined:maybe(num),best:maybe(result)})),
  diagnosis:shape({notes:list(text),steps:num,source:text})})
const proposal=shape({teams:list(list(shape({id:text,variant:maybe(num)}))),lines:list(list(text)),search})
export const planned=(v:unknown):v is Run & Value<typeof proposal>=>run(v)&&proposal(v)
export type Plan=Value<typeof planned>
export const edited=shape({lines:list(list(text)),state,result,kept:num,firstChanged:maybe(num),
  conflict:maybe(shape({step:num,reason:text})),search:maybe(shape({expanded:num,budget:text}))})
export type Edited=Value<typeof edited>
export const guards={text,num,bool,list,dict,maybe,shape,record,relic}
export type {Value}
