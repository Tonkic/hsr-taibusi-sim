<script lang="ts">
  import { onMount } from 'svelte'
  import type { ApiClient } from '../../api/client.ts'
  import type { Inspection } from '../../api/schema.ts'
  import { Requests, type Session } from '../../app/session.ts'
  import { number } from '../battle/display.ts'
  import AxisEdit from './AxisEdit.svelte'
  import {exportRun,summary,describeCommand,type Adopt} from './planning.ts'
  let {api,session,current,seek,restore,adopt,undo,planner}:{api:ApiClient;session:Session;current:Session;seek:(n:number,auto?:boolean)=>void;restore:(file:File)=>void;adopt:Adopt;undo?:()=>void;planner:()=>void} = $props()
  let filter=$state(''),who=$state('')
  let file=$state.raw<File>()
  let node = $derived(session.node)
  let line = $derived(session.lines[node])
  let cursor=$derived(current.lines[node].length)
  let team=$derived(session.run.states[node])
  let cards=$derived.by(()=>{
    const log=Map.groupBy(team.log,x=>x.step)
    return line.map((code,i)=>({code,i,events:log.get(i+1)??[]}))
  })
  let data = $state.raw<Inspection>()
  let index = $state(0)
  let error = $state('')
  const gate = new Requests()
  function load(i:number) {
    data = undefined; index = i; error = ''
    gate.latest('inspect', signal => api.inspect({...session.config,lines:session.lines,edit:{mode:'inspect',node,index:i}},signal),
      value=>data=value, reason=>error=reason, ()=>{})
  }
  onMount(()=>{
    if (line.length) load(Math.max(0,cursor-1))
    return ()=>gate.cancel('inspect')
  })
</script>
{#snippet change(label:string,before:number,after:number|undefined)}
  <div class="diff"><span>{label}</span><span>{number(before,3)}</span>→<b>{after==null?'—':number(after,3)}</b></div>
{/snippet}
{#if !api.demo}
  <div class="lab axisHead">
    <small>完整轴 · {summary(session.run.result)}</small>
    <div class="pair"><button onclick={planner}>AI 搜轴</button><button onclick={()=>exportRun(current)}>导出当前回放</button></div>
    {#if line.length}
      <div class="pair"><button onclick={()=>seek(0,true)}>播放本队</button><button onclick={()=>seek(Infinity)}>全轴结算</button><button onclick={()=>seek(index+1)}>定位到本步后</button><button onclick={()=>exportRun(session)}>导出完整回放</button></div>
      <small>当前 {cursor} / {line.length} 步 · 定位不删轴，改出另一招才接管。</small>
    {/if}
    {#if undo}<button onclick={undo}>撤销上次采纳</button>{/if}
    {#if line.length}<button onclick={()=>adopt({config:session.config,node,lines:session.lines.map((l,i)=>i===node?l.slice(0,-1):l)})}>撤回本队最后一步</button>{/if}
  </div>
{/if}
{#if !line.length}
  <p>还没有行动。释放招式后，可在这里检查该步的前后变化。</p>
{:else}
  <div class="seek">
    <button class="secondary" disabled={!index} onclick={()=>load(index-1)}>上一步</button>
    <select aria-label="跳转步骤" value={index} onchange={e=>load(+e.currentTarget.value)}>
      {#each line as _,i}<option value={i}>第 {i+1} / {line.length} 步</option>{/each}
    </select>
    <button class="secondary" disabled={index===line.length-1} onclick={()=>load(index+1)}>下一步</button>
  </div>
  {#if !api.demo}<div class="lab"><div class="pair"><select aria-label="筛选行动" bind:value={filter}><option value="">全部行动</option><option value="key">关键行动</option><option value="ult">终结技</option></select><select aria-label="筛选行动者" bind:value={who}><option value="">全部队员</option>{#each team.party as p}<option value={p.id}>{p.name}</option>{/each}</select></div></div>{/if}
  <div class="tabs">{#each cards.filter(c=>(!who||c.code.startsWith(who+':'))&&(!filter||c.code.includes(':ult:')||filter==='key'&&c.events.some(x=>['break','follow','phase','wave'].includes(x.kind)))) as {code,i,events} (i)}
    <button aria-label={`第 ${i+1} 步`} aria-pressed={index===i} onclick={()=>load(i)}>第 {i+1} 步{#if !api.demo}<br/>{describeCommand(code,session)}<br/><small>{events[0]?.av??'—'} AV · 波次 {events[0]?.wave??'—'}</small>{/if}</button>
  {:else}<small>没有匹配的行动</small>{/each}{#if api.demo}<small>只读</small>{/if}</div>
  {#if error}
    <p role="alert">{error}</p><button class="secondary" onclick={()=>load(index)}>重试检查</button>
  {:else if data}
    {const before=$derived(data.before)}
    {const after=$derived(data.after)}
    <h3>{data.choices.find(c=>c.command===line[index])?.label ?? line[index]}</h3>
    {#if !api.demo}{#key index}<AxisEdit {api} {session} {index} {adopt} choices={data.choices}/>{/key}{/if}
    <p>本步累计伤害差　<strong>{number(data.damage)}</strong><br/><small>含推进至下次决策时的自动结算</small></p>
    <div class="diff"><small>状态对比</small><small>出手前</small><span></span><small>下一决策点</small></div>
    {@render change('战技点',before.sp,after.sp)}
    {#if before.spCap!=null}{@render change('战技点上限',before.spCap,after.spCap??undefined)}{/if}
    {#if before.punchlines || after.punchlines}{@render change('笑点',before.punchlines??0,after.punchlines??undefined)}{/if}
    {#if before.effectivePunchlines!=null && before.effectivePunchlines!==after.effectivePunchlines}{@render change('有效笑点',before.effectivePunchlines,after.effectivePunchlines??undefined)}{/if}
    {#if before.ahaEta!=null || after.ahaEta!=null}<p>阿哈剩余 AV　{before.ahaEta??'—'} → {after.ahaEta??'—'}</p>{/if}
    {@render change('行动值 AV',before.av,after.av)}
    {#each before.party as p}
      {const next=$derived(after.party.find(m=>m.id===p.id))}
      {#if p.energy!==next?.energy}{@render change(`${p.name} · ${p.mechanics?.gauge||'能量'}`,p.energy,next?.energy)}{/if}
      {#if p.mechanics && next?.mechanics}
        {#each ['shield','points','charges','phase','bank','applause','cooldown'] as k,i}
          {const key=$derived(k as 'shield'|'points'|'charges'|'phase'|'bank'|'applause'|'cooldown')}
          {#if p.mechanics[key]!==next.mechanics[key]}{@render change(p.name+' · '+['护盾','计数','次数','形态','累计','好活当赏','冷却'][i],p.mechanics[key],next.mechanics[key])}{/if}
        {/each}
        {#if p.mechanics.elation!=null && next.mechanics.elation!=null && p.mechanics.elation!==next.mechanics.elation}{@render change(p.name+' · 欢愉度 %',p.mechanics.elation*100,next.mechanics.elation*100)}{/if}
        {#if p.mechanics.effectiveApplause!=null && p.mechanics.effectiveApplause!==next.mechanics.effectiveApplause}{@render change(p.name+' · 有效好活当赏',p.mechanics.effectiveApplause,next.mechanics.effectiveApplause??undefined)}{/if}
      {/if}
      {#if p.hp!==next?.hp}{@render change(p.name+' · 生命',p.hp,next?.hp)}{/if}
    {/each}
    {#each before.enemies as e}
      {const next=$derived(after.enemies.find(t=>t.key===e.key))}
      {#if e.hp!==next?.hp}{@render change(e.key.toUpperCase()+' · 生命',e.hp,next?.hp)}{/if}
      {#if e.tough!==next?.tough}{@render change(e.key.toUpperCase()+' · 韧性',e.tough,next?.tough)}{/if}
    {/each}
    <h3>关联结算</h3>
    {#each session.run.states[node].log.filter(entry=>entry.step===index+1) as entry}
      <p>{entry.text}　<strong>{number(entry.amount)}</strong></p>
    {/each}
    <h3>个人资源与效果</h3>
    {#each data.resourceChanges ?? [] as r}
      <p>{r.av} AV · {r.actor} · {r.event} · 溢出 {r.overflow}</p>
      {@render change(r.label,r.before,r.after)}
    {:else}<p>无个人资源记录</p>{/each}
    {#each data.effects as effect}
      <p>{effect.label} · {effect.target} · {effect.kind}<br/>{effect.source} / {effect.cause} · 剩余 {effect.turns} 回合</p>
    {:else}<p>无效果变化</p>{/each}
    <details><summary>当时可选的指令 · {data.choices.length}</summary>
      {#each data.choices as c}<p>{c.label}</p>{/each}
    </details>
  {:else}<p role="status">正在读取该步…</p>{/if}
{/if}
{#if !api.demo}
  <h3>本机回放</h3>
  <input type="file" aria-label="选择回放 JSON" accept=".json,application/json" onchange={e=>file=e.currentTarget.files?.[0]}/>
  <p>选择 star-lab-1 文件，由本机 Rust 复算。成功后替换当前战场、行动轴和配装草稿。</p>
  <button class="primary" disabled={!file} onclick={()=>file&&restore(file)}>复算并打开回放</button>
{/if}
<style>
  .axisHead{gap:6px;margin-bottom:12px}
  .seek{display:flex;gap:5px;margin-bottom:10px}.seek button{padding:0 8px;font-size:14px}.seek select{flex:1;min-width:0;background:#14253d;color:var(--ink);border:1px solid #39526b;border-radius:5px;text-align:center}
  .tabs{flex-wrap:nowrap;overflow:auto;padding:3px 0;scrollbar-width:thin}.tabs button{flex:none;min-height:36px}.tabs small{white-space:nowrap}input{max-width:100%;font:inherit;color:var(--sub)}
</style>
