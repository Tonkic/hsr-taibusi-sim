<script lang="ts">
  import {onDestroy} from 'svelte'
  import {Requests,type Session} from '../../app/session.ts'
  import type {ApiClient} from '../../api/client.ts'
  import type {Budget,Edited,EditBody,Inspection} from '../../api/schema.ts'
  import {budgets,describeCommand,editCandidate,exportRun,outcome,summary,type Adopt,type Position} from './planning.ts'
  import {number} from '../battle/display.ts'
  let {session,api,choices,adopt,index}:{session:Session;api:ApiClient;choices:Inspection['choices'];adopt:Adopt;index:number}=$props()
  const gate=new Requests()
  let mode=$state<EditBody['edit']['mode']>('replace'),budget=$state<Budget>('balanced'),resume=$state(false)
  let node=$derived(session.node),original=$derived(session.lines[node][index])
  let legal=$derived(choices.filter(c=>mode!=='insert'||c.command.includes(':ult:')))
  let command=$derived(legal.find(c=>c.command!==original)?.command??legal[0]?.command)
  let busy=$state(false),error=$state(''),review=$state.raw<{data:Edited;candidate:Position}>()
  function cancel(){gate.cancel('edit');busy=false}
  onDestroy(cancel)
  function preview(){
    const body:EditBody={...session.config,lines:session.lines,edit:{node,index,mode,budget,continue:resume,command:mode==='optimize'?undefined:command}}
    busy=true;error=''
    gate.latest('edit',async signal=>{
      const data=await api.edit(body,signal)
      return {data,candidate:editCandidate(session,body,data)}
    },r=>review=r,m=>error=m,()=>busy=false)
  }
</script>
<details class="lab editAxis"><summary>编辑第 {index+1} 步 · 替换 / 插入 / 重排</summary>
  {#if review}
    {const data=$derived(review.data)}
    {const old=$derived(session.run.states[node])}
    <div class="brief verdict">
      <strong>{data.firstChanged?`首个变化：第 ${data.firstChanged} 步`:'轴未改变'} · {data.lines[node].length} 步</strong>
      <small>原局　{summary(session.run.result)}</small><b>{summary(data.result)}</b>
      <p>{outcome[old.outcome]} → {outcome[data.state.outcome]}<br/>伤害 {number(old.damage)} → {number(data.state.damage)}<br/>AV {number(old.av)} → {number(data.state.av)}</p>
      {#if mode!=='optimize'}<small>沿用后续 {data.kept} 步</small>{/if}
      {#if data.conflict}<strong>原轴第 {data.conflict.step} 步冲突：{data.conflict.reason}</strong>{/if}
      {#if data.search}<small>已续搜 · 展开 {data.search.expanded} 个节点</small>{/if}
      <ol class="commands" start={index+1}>{#each data.lines[node].slice(index) as c}<li>{describeCommand(c,session)}</li>{/each}</ol>
      <button class="primary" onclick={()=>review&&adopt(review.candidate)}>采纳改轴并复算</button>
      <div class="pair"><button onclick={()=>review&&exportRun(review.candidate)}>导出候选回放</button><button onclick={()=>review=undefined}>放弃候选</button></div>
    </div>
  {:else}
    <fieldset disabled={busy}>
      <label>改轴方式<select bind:value={mode}><option value="replace">替换本步</option><option value="insert">在本步前插入终结技</option><option value="optimize">从本步起重新搜轴</option></select></label>
      {#if mode!=='optimize'}
        {#if legal.length}<label>新指令<select bind:value={command}>{#each legal as c}<option value={c.command}>{c.label}</option>{/each}</select></label>
        {:else}<small>该决策点没有可插入的终结技。</small>{/if}
        <label><input type="checkbox" bind:checked={resume}/>沿用合法后缀，再自动续搜</label>
      {/if}
      {#if resume||mode==='optimize'}<label>搜索预算<select bind:value={budget}>{#each Object.entries(budgets) as [id,name]}<option value={id}>{name}</option>{/each}</select></label>{/if}
      <button class="primary" disabled={mode!=='optimize'&&!command} onclick={preview}>预览改轴</button>
      <button onclick={()=>adopt({config:session.config,node,lines:session.lines.map((l,i)=>i===node?l.slice(0,index):l)})}>回到本步前并接管</button>
    </fieldset>
    {#if busy}<button onclick={cancel}>取消计算</button>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
  {/if}
</details>
