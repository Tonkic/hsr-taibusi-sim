<script lang="ts">
  import type { Member,Profile } from '../../api/schema.ts'
  import Icon from '../../design/Icon.svelte'
  import { elements,number } from '../battle/display.ts'
  import { bonus } from './labels.ts'
  import type {Trace} from './graph.ts'
  import {getContext} from 'svelte'
  const describe=getContext<typeof import('./traceText.ts').describe>('traceNotes')
  let {actor,live,trace=$bindable()}:{actor:Profile;live?:Member;trace:Trace}=$props()
  const ids=['basic','skill','ult','talent'] as const
  let learned=$derived(live?.coverage?.levels?.[ids[trace.point-1]])
  let level=$derived(Math.max(1,Math.min(trace.level,learned??trace.level)))
  let selected=$derived(trace.skills[0])
  let req=$derived(trace.requirements[level-1])
  let params=$derived((selected?selected.params:trace.params)[level-1]??[])
  let detail=$derived(describe(selected?.id??trace.id,params))
  let before=$derived(actor.traces.filter(t=>trace.links.includes(t.id)))
  let after=$derived(actor.traces.filter(t=>t.links.includes(trace.id)))
  let requirement=$derived([req?.promotion?`角色突破 ${req.promotion} 阶`:'',req?.level?`角色等级 ${req.level}`:''].filter(Boolean).join(' · '))
  const effects:Record<string,string>={单攻:'攻击指定的单个目标',扩散:'攻击主目标和相邻目标',群攻:'攻击敌方全体',弹射:'对敌方发动多次弹射攻击',回复:'为我方恢复生命值',辅助:'向我方提供增益',防御:'为我方提供防护',强化:'强化自身或技能',妨害:'对敌人施加负面效果',召唤:'召唤单位参与战斗'}
</script>
<h3>{selected?.kind||trace.kind||(trace.props.length?'属性加成':'额外能力')}<small>{selected?.element?`${elements[selected.element]??selected.element}属性　`:''}{selected?.effect||trace.effect}</small></h3>
<h2 class="detailName">{selected?.name||trace.name}</h2>
{#if trace.skills.length>1}
  <select aria-label="关联技能" bind:value={selected}>
    {#each trace.skills as skill,i}<option value={skill}>{i+1} · {skill.name||skill.id}</option>{/each}
  </select>
{/if}
{#if trace.level>1}
  <div class="rankLine">
    <span>{learned!=null?`本场 Lv. ${learned}`:'等级预览'}</span>
    <button aria-label="降低行迹预览等级" disabled={level<=1} onclick={()=>level--}>−</button>
    <b>Lv. {level} / {trace.level}</b>
    <button aria-label="提高行迹预览等级" disabled={level>=trace.level} onclick={()=>level++}>＋</button>
  </div>
{/if}
{#if detail || trace.props.length}
  <p class="effect">{detail||`解锁后，${actor.name}获得以下加成：`}{bonus(trace.props)}</p>
{:else}
  {#if effects[selected?.effect]}<p class="effect">{effects[selected.effect]}。</p>{/if}
  <small>本机未收录完整效果说明。{params.length?'下列数值按资料原顺序显示。':''}</small>
  {#each params as value,i}<div class="stat">参数 {i+1}<b>{number(value,6)}</b></div>{/each}
{/if}
<div class="stat">{level===1?'解锁条件':'升级条件'}<b>{requirement||(req?.level===0 && req?.promotion===0?'无额外等级要求':'暂无记录')}</b></div>
<h3>前置行迹</h3>
{#each before as t}
  <button class="skillLine" onclick={()=>trace=t}>{t.name}<Icon name="arrow" size={17}/></button>
{:else}<small>无前置节点</small>{/each}
{#if after.length}
  <h3>后续行迹</h3>
  {#each after as t}
    <button class="skillLine" onclick={()=>trace=t}>{t.name} <small>{bonus(t.props)}</small><Icon name="arrow" size={17}/></button>
  {/each}
{/if}
<style>
  .rankLine {display:flex;align-items:center;gap:6px;justify-content:space-between;margin:12px 0}
  .rankLine b {font-size:15px;color:var(--gold);white-space:nowrap}.rankLine span{font-size:13px;color:#cad7ea;margin-right:auto}
  .rankLine button{width:36px;min-height:36px;border:1px solid #c1d4ff55;border-radius:50%;font-size:19px}
  .rankLine button:disabled{opacity:.5}select{width:100%;margin-bottom:10px}
</style>
