import { number } from '../battle/display.ts'
import type { RelicSet } from '../../api/schema.ts'
import { formatTier,tiers } from './setText.ts'

export const paths:Record<string,string>={Knight:'存护',Rogue:'巡猎',Mage:'智识',Warlock:'虚无',Warrior:'毁灭',Shaman:'同谐',Priest:'丰饶',Memory:'记忆',Elation:'欢愉'}
export const slots:Record<string,string>={HEAD:'头部',HAND:'手部',BODY:'躯干',FOOT:'脚部',NECK:'位面球',OBJECT:'连结绳'}
export const setType=(s:RelicSet)=>s.kind==='planar'?'位面饰品':'隧洞遗器'
export const image=(hash:string|null|undefined)=>hash?`/dossier/${hash}.webp`:undefined
const names:Record<string,string>={
  HPDelta:'生命值',AttackDelta:'攻击力',DefenceDelta:'防御力',BaseSpeed:'基础速度',SpeedDelta:'速度',
  HPAddedRatio:'生命值提高',AttackAddedRatio:'攻击力提高',DefenceAddedRatio:'防御力',SpeedAddedRatio:'速度提高',
  HealRatioBase:'治疗量加成',HealTakenRatio:'受治疗量加成',CriticalChanceBase:'暴击率',CriticalDamageBase:'暴击伤害',
  IceAddedRatio:'冰属性伤害',PhysicalAddedRatio:'物理属性伤害',FireAddedRatio:'火属性伤害',QuantumAddedRatio:'量子属性伤害',
  ThunderAddedRatio:'雷属性伤害',WindAddedRatio:'风属性伤害',ImaginaryAddedRatio:'虚数属性伤害',AllDamageTypeAddedRatio:'全属性伤害',
  StatusProbabilityBase:'效果命中',StatusResistanceBase:'效果抵抗',SPRatioBase:'能量恢复效率',BreakDamageAddedRatioBase:'击破特攻',ElationDamageAddedRatioBase:'欢愉度'
}
const fullName=(key:string)=>names[key]??key
// Relic values already distinguish flat and percentage stats by their unit.
export const label=(key:string)=>fullName(key).replace(/提高$/,'')
export function bonus(props:{type:string;value:number}[],format=fullName) {
  return props.map(({type,value})=>`${format(type)} +${type.endsWith('Delta')||type==='BaseSpeed'?number(value):number(value*100)+'%'}`).join('、')
}
export const attributes=[['hp','生命值','heart'],['atk','攻击力','basic'],['def','防御力','guard'],['spd','速度','Wind'],['crit_rate','暴击率','target'],['crit_dmg','暴击伤害','bolt']] as const

// Reference descriptions only: enough pieces does not imply a conditional effect is active.
export function setEffect(set:RelicSet,index:number){return effectText(set,index,tiers)}
export function effectText(set:RelicSet,index:number,templates:typeof tiers=set.templates??[]){
  const description=formatTier(set,index,templates)
  if(description)return description
  const values=set.params[index]??[]
  const base=bonus(set.bonuses[index],label)
  const pct=(i:number)=>number(values[i]*100)+'%'
  if(set.id==='301'&&index===0&&values.length===3)return `${base}。速度达到 ${values[1]} 时，攻击力额外 +${pct(2)}。`
  if(set.id==='308'&&index===0&&values.length===3)return `${base}。速度达到 ${values[1]} 时，进入战斗时行动提前 ${pct(2)}。`
  return base||'暂无静态加成记录'
}
