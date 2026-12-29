<script lang="ts">
  import type { Cone } from '../../api/schema.ts'
  import { number } from '../battle/display.ts'
  import { paths,bonus } from './labels.ts'
  let {cone,rank=1,level,wearers=[]}:{cone:Cone;rank?:number;level?:number;wearers?:string[]}=$props()
  let selected=$derived(rank)
</script>
<div class="eyebrow"><span>{paths[cone.path]??cone.path}　/　光锥</span><strong>{'★'.repeat(cone.rarity)}</strong></div>
<h2>{cone.name}</h2>
{#if level}<p>已装备　等级 {level}　·　叠影 {rank} 阶</p>{:else if wearers.length}<p>队伍中装备：{wearers.join('、')}</p>{/if}
<h3>初始属性 <small>Lv. 1</small></h3>
<div class="cone-stats">
  {#each [['hp','生命值'],['atk','攻击力'],['def','防御力']] as [key,name]}
    <div><small>{name}</small><b>{number(cone.base[key as keyof typeof cone.base])}</b></div>
  {/each}
</div>
<h3>光锥技能 <strong>{cone.skill}</strong></h3>
<div class="pills" role="group" aria-label="查看叠影等级">
  {#each cone.ranks as _,i}<button aria-pressed={selected===i+1} onclick={()=>selected=i+1}>{i+1} 阶</button>{/each}
</div>
<p class="effect">{bonus(cone.ranks[selected-1]??[])||'本阶暂无静态加成记录'}</p>
<small>仅展示资料库中的静态属性，切换叠影等级不改变队伍装备。</small>
<style>
  .cone-stats {display:grid;grid-template-columns:repeat(3,1fr);padding:12px 0;background:#a8cbfa0a}
  .cone-stats div{text-align:center}.cone-stats div+div{border-left:1px solid #9ab0ce4a}.cone-stats b{font-size:20px;display:block}
</style>
