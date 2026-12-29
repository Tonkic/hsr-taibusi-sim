<script lang="ts">
  import {onDestroy,tick} from 'svelte'
  import {Requests,type Session} from '../../app/session.ts'
  import type {ApiClient} from '../../api/client.ts'
  import type {Budget,Plan,PlanBody,Build} from '../../api/schema.ts'
  import {number} from '../battle/display.ts'
  import {budgets,describeCommand,exportRun,outcome,planCandidate,rosterName,sides,summary,type Adopt,type Position} from './planning.ts'
  let {api,session,adopt,stock,editTeams,stage}:{api:ApiClient;session:Session;adopt:Adopt;stock?:Record<string,Build>;editTeams:()=>void;stage:()=>void}=$props()
  let current=$derived(session.config),active=$derived(current.teams.flat().map(p=>p.id))
  let mode=$state('continue'),budget=$derived<Budget>(current.budget??'balanced'),cap=$derived(current.cap??Math.max(8,session.run.result.gold))
  let count=$derived(current.countBy??'item'),pool=$derived([...(current.pool??active)]),filter=$state(''),source=$derived(current.worn?'current':'example')
  let worn=$derived(source==='stock'?stock:source==='current'?current.worn:undefined)
  let matches=$derived(Object.keys(session.options.roster).filter(id=>!worn||worn[id]).filter(id=>[id,rosterName(session,id),session.options.roster[id][0]?.role].some(x=>x.includes(filter.trim()))))
  let auto=$derived(mode==='auto'),prefix=$derived(session.lines.map(l=>l.length))
  let busy=$state(false),error=$state(''),result=$state.raw<{plan:Plan;candidate:Position}>(),review=$state<HTMLElement>()
  const requests=new Requests()
  function cancel(){requests.cancel('plan');busy=false}
  onDestroy(cancel)
  async function reveal(){await tick();review?.scrollIntoView({block:'nearest'})}
  function search(){
    const ids=auto?[...pool]:active
    if(!ids.length){error='请至少选择一名候选角色';return}
    const chosen=auto?worn:current.worn
    const body:PlanBody={...current,auto,cap,budget,countBy:count,pool:ids,teams:auto?undefined:current.teams,
      lines:session.lines.map((line,i)=>mode==='continue'?line.slice(0,prefix[i]):[]),
      worn:chosen?Object.fromEntries(ids.map(id=>[id,chosen[id]])):undefined,equipment:chosen?'inventory':'example'}
    busy=true;error='';result=undefined
    requests.latest('plan',async signal=>{
      const plan=await api.plan(body,signal)
      return {plan,candidate:planCandidate(session,body,plan)}
    },v=>{result=v;void reveal()},msg=>error=msg,()=>busy=false)
  }
</script>
<div class="lab planner">
  <div class="brief"><small>{session.run.stage.name} · 第 {current.floor} 层 · 种子 {current.seed}</small>
    <b>{session.run.result.rule}</b><div class="pair"><button onclick={stage}>调整关卡</button><button onclick={editTeams}>手动编队</button></div>
  </div>
  {#if result}
    {const p=$derived(result.plan)}
    <section bind:this={review} class="brief verdict" aria-label="搜轴结果">
      <small>已复算 · 尚未采纳</small><strong>{summary(p.result)}</strong>
      <small>原局　{summary(session.run.result)}</small>
      <div class="statline">{number(p.result.av,3)} AV · 进度 {number(p.result.progress*100)}% · {p.search.diagnosis.steps} 步</div>
      {#each p.states as state,i}
        <details><summary>{sides[state.side]} · {outcome[state.outcome]??state.outcome} · {p.lines[i].length} 步 · {number(state.damage)} 伤害</summary>
          <p>{state.party.map(m=>`${m.name}（${m.cone||'无光锥'}）`).join(' / ')}</p>
          <ol class="commands">{#each p.lines[i] as cmd}<li>{describeCommand(cmd,session)}</li>{/each}</ol>
        </details>
      {/each}
      <details><summary>搜索诊断 · 展开 {number(p.search.expanded)} 个节点</summary>
        <p>{p.search.engine} · {p.search.threads} 线程 · {p.search.elapsed??'—'} 秒</p>
        {#each p.search.tiers as t}<p>{t.gold} 金 · {t.teams??'—'} 组 · 精搜 {t.refined??'—'} 组 · {t.best?.passed?'达标':'未达标'}</p>{/each}
        {#each p.search.diagnosis.notes as note}<p>{note}</p>{/each}
      </details>
      <small>复算通过不等于通关。采纳后替换本场全部队伍与行动轴，可在行动轴中撤销。</small>
      <button class="primary" onclick={()=>result&&adopt(result.candidate)}>采纳并复算</button>
      <div class="pair"><button onclick={()=>result&&exportRun(result.candidate)}>导出候选回放</button><button onclick={()=>result=undefined}>返回调整</button></div>
    </section>
  {:else}
    <form onsubmit={e=>{e.preventDefault();search()}}>
      <fieldset disabled={busy}>
        <label>搜索方式<select bind:value={mode}><option value="continue">固定队伍 · 保留前缀</option><option value="fresh">固定队伍 · 从头搜轴</option><option value="auto">自动配队 · 从头搜轴</option></select></label>
        {#if auto}
          <label>装备来源<select value={source} onchange={e=>{source=e.currentTarget.value;pool=active.filter(id=>!worn||worn[id])}}>
            <option value="example">合成装备</option>{#if current.worn}<option value="current">本场模拟配装</option>{/if}{#if stock}<option value="stock">导入库存 · 当前穿戴</option>{/if}
          </select></label>
          <div class="pair"><b>候选池 · {pool.length} 人</b><button type="button" onclick={()=>pool=[]}>清空选择</button></div>
          <small>服务支持最多 20 名自动配队候选。手动出战名单不受此限制。</small>
          <input aria-label="筛选候选" placeholder="角色名、ID 或定位" bind:value={filter}/>
          <div class="pool">{#each matches as id}<label><input type="checkbox" bind:group={pool} value={id}/>{rosterName(session,id)}</label>{:else}<small>没有匹配的候选</small>{/each}</div>
        {:else}
          {#each session.run.states as state,i}
            <div class="stripline"><b>{sides[state.side]}</b>　{state.party.map(m=>m.name).join(' · ')}
              {#if mode==='continue' && session.lines[i].length}<label>保留步数<input aria-label={`${sides[state.side]}保留步数`} type="number" required min="0" max={session.lines[i].length} bind:value={prefix[i]}/></label>{/if}
            </div>
          {/each}
        {/if}
        <label>搜索预算<select bind:value={budget}>{#each Object.entries(budgets) as [key,name]}<option value={key}>{name}</option>{/each}</select></label>
        <label>金数上限<input type="number" required min="0" max={current.teams.length===3?144:96} bind:value={cap}/></label>
        <label>金数口径<select bind:value={count}><option value="item">按件</option><option value="copy">按副本</option></select></label>
        <button class="primary">{busy?'正在搜轴…':'开始搜轴'}</button>
      </fieldset>
    </form>
    {#if busy}<button class="secondary" onclick={cancel}>取消搜索</button>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
    <small>仅在本机搜索。关闭或取消不会替换当前战场；有限搜索未达标不表示无解。</small>
  {/if}
</div>
