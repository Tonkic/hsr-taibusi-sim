<script lang="ts">
  import type {Archive} from '../../api/schema.ts'
  import {label} from '../dossier/labels.ts'
  import {details,value,type Candidate,type Item} from './fitting.ts'
  import {adjust,hits,mainChoice,maxStep,optionName,options} from './tuning.ts'
  let {data,candidate,item,update}:{data:Archive;candidate:Candidate;item:Item;update:(item:Item)=>void}=$props()
  let mode=$state<'hits'|'value'>('hits')
  let group=$derived(options(data,candidate))
  let stats=$derived(details(data,{...candidate,item}))
  let spent=$derived(hits(item))
  let adjusting=$derived(mode==='hits'?'命中次数':'词条数值')
  function primary(id:number){
    const a=group.main.find(a=>a.id===id)
    if(a)update(mainChoice(item,a,group.sub))
  }
  function secondary(i:number,id:number){
    update({...item,subs:item.subs.with(i,{...item.subs[i],id})})
  }
</script>
<div class="tuner">
  <div class="affix mainStat">
    {#if group.main.length>1}
      <select aria-label="自定义主属性" value={item.main} onchange={e=>primary(Number(e.currentTarget.value))}>
        {#each group.main as a}<option value={a.id}>{label(a.property)}</option>{/each}
      </select>
    {:else}{label(stats[0].property)}{/if}
    <b>{stats[0].text}</b>
  </div>
  <div class="mode" role="group" aria-label="调节方式">
    <button aria-pressed={mode==='hits'} onclick={()=>mode='hits'}>命中次数</button>
    <button aria-pressed={mode==='value'} onclick={()=>mode='value'}>词条数值</button>
    <strong aria-live="polite">{spent} / 5 次</strong>
  </div>
  {#each item.subs as s,i}
    {#if s.count!=null && s.step!=null}
    {const row=$derived(stats[i+1])}
    {const affix=$derived(group.sub.find(a=>a.id===s.id)!)}
    {const name=$derived(optionName(row.property))}
    <div class={['adjust',{fine:mode==='value'}]}>
      <select aria-label={`副属性 ${i+1}`} value={s.id} onchange={e=>secondary(i,Number(e.currentTarget.value))}>
        {#each group.sub as a}
          <option value={a.id} disabled={stats.some((r,j)=>j!==i+1&&r.property===a.property)}>{optionName(a.property)}</option>
        {/each}
      </select>
      <button aria-label={`减少${name}${adjusting}`} disabled={mode==='hits'?s.count===1:s.step===0} onclick={()=>update(adjust(item,i,mode,-1))}>−</button>
      <b>{mode==='hits'?`+${s.count-1}`:row.text}</b>
      <button aria-label={`增加${name}${adjusting}`} disabled={mode==='hits'?spent>=5:s.step>=maxStep(s)} onclick={()=>update(adjust(item,i,mode,1))}>＋</button>
      <span>{mode==='hits'?row.text:`+${s.count-1}`}</span>
      {#if mode==='value'}
        <small>范围 {value(affix.property,affix.base*s.count)} – {value(affix.property,affix.base*s.count+affix.step*maxStep(s))}　·　第 {s.step+1} / {maxStep(s)+1} 档</small>
      {/if}
    </div>
    {/if}
  {/each}
  <small class="hint">{spent<4?`还需分配 ${4-spent} 次才能试穿。`:spent===5?'初始 4 条，已分满。先减一次，再分配给其他词条。':'初始 3 条，已命中 4 次。再加一次按初始 4 条计算。'}</small>
</div>
<style>
  .tuner{container-type:inline-size;font-size:15px;clear:both}
  .tuner select{min-width:0;width:100%;padding:0 3px;font-size:14px;border:0;background:#16223b88;border-radius:5px;color:inherit;min-height:38px;cursor:pointer}
  option{background:#13213a;color:var(--ink)}option:disabled{color:#8593ab}
  .mainStat select{width:auto;flex:1;font-size:16px;background:transparent;font-weight:600}
  .mode{display:flex;align-items:center;gap:3px;padding:4px 0;font-size:14px}
  .mode button{border-radius:20px;padding:0 10px;min-height:38px;color:var(--sub)}
  .mode [aria-pressed=true]{color:#fff1cd;background:#e1c28124;box-shadow:inset 0 0 0 1px #e1c28177}
  .mode strong{margin-left:auto;font-weight:500}
  .adjust{display:grid;grid-template-columns:minmax(0,1fr) 40px 40px 40px 58px;gap:3px;align-items:center;padding:4px 0;border-bottom:1px solid #adbbd52b}
  .adjust.fine{grid-template-columns:minmax(0,1fr) 40px 60px 40px 38px}
  .adjust button{border-radius:50%;background:#9bb5df1f;color:#ffe5b1;font-size:21px;min-height:40px;line-height:1}
  .adjust button:disabled{background:#65768518;color:#8894a6}
  .adjust button:enabled:hover{background:#ffe5b1;color:#17243a}
  .adjust b{text-align:center;color:var(--gold);font-weight:600}.adjust span{text-align:right;white-space:nowrap}
  .adjust small{grid-column:1/-1;text-align:right;font-size:12px}.hint{display:block;margin-top:8px;line-height:1.5}
  @container(max-width:318px){.adjust{grid-template-columns:minmax(0,1fr) 36px 31px 36px 51px;font-size:14px;gap:2px}.adjust.fine{grid-template-columns:minmax(0,1fr) 36px 53px 36px 29px}.adjust button{min-height:36px}.mode button{padding:0 7px}.adjust select{font-size:13px;padding:0}}
</style>
