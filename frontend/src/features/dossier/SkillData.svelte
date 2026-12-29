<script lang="ts">
  import {getContext} from 'svelte'
  import type {Combat} from '../../api/schema.ts'
  import type {Workshop} from '../inventory/loadout.ts'
  const describe=getContext<typeof import('./traceText.ts').describe>('traceNotes')
  import {number} from '../battle/display.ts'
  let {id,release,rank}:{id:string;release:string;rank:number}=$props()
  const lab=getContext<Workshop>('workshop')
  let data=$state.raw<Combat>(),message=$state(''),tries=$state(0)
  let actor=$derived(data?.characters[id])
  $effect(()=>{
    void tries
    const abort=new AbortController()
    message='';data=undefined
    lab.api.combat(release,id,rank,abort.signal).then(value=>{if(!abort.signal.aborted)data=value},e=>{if(!abort.signal.aborted)message=e.message})
    return ()=>abort.abort()
  })
</script>
{#if message}<p>{message}</p><button class="secondary" onclick={()=>tries++}>重读战斗资料</button>
{:else if data && actor}
  <h3>技能等级 <small>满行迹 · 星魂 {rank}</small></h3>
  {#if actor.coverage.missingEidolons?.length}<p>战斗模型未完整覆盖星魂：{actor.coverage.missingEidolons.join('、')}</p>{/if}
  {#each Object.entries(actor.forms) as [form,info]}
    {#if form!==id || Object.keys(actor.forms).length>1}<h3>形态 {form}</h3>{/if}
    {#each info.skills as key}
      {const skill=$derived(actor.resolved[key])}
      <details class="resolved"><summary>{data.skills[key]?.name||key} <b>Lv. {skill?.level??'—'}{skill?.rankBonus?`（星魂 +${skill.rankBonus}）`:''}</b></summary>
        {#if skill?.params?.length}<p>{describe(key,skill.params)||`参数：${skill.params.map(v=>number(v,6)).join(' / ')}`}</p>
        {:else}<p>{skill?.level==null?'本形态未解析等级':'本级暂无参数'}</p>{/if}
      </details>
    {/each}
  {/each}
  <h3>行迹与等级预览</h3>
{:else}<p role="status">读取战斗资料…</p>{/if}
<style>
  .resolved{border-bottom:1px solid #b4d4ff26;padding:10px 0;font-size:14px}summary{cursor:pointer;line-height:1.7}b{float:right;color:var(--cyan);font-size:13px}
</style>
