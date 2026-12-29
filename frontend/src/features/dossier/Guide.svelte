<script lang="ts">
  import {getContext} from 'svelte'
  import type {Archive,GuideBook,GuidePreview} from '../../api/schema.ts'
  import type {Workshop} from '../inventory/loadout.ts'
  import type {Book,Candidate,Fitting} from '../inventory/fitting.ts'
  import {recommend} from '../inventory/recommend.ts'
  import {optionName} from '../inventory/tuning.ts'
  import {slots} from './labels.ts'
  let {id,rank,data,pool,fit,draftKey,review}:{id:string;rank:number;data:Archive;pool:Candidate[];fit:Fitting;draftKey:string;review:()=>void}=$props()
  const lab=getContext<Workshop>('workshop'),book=getContext<Book>('relicBook')
  let guide=$state.raw<GuideBook>(),plan=$state.raw<GuidePreview>()
  let error=$state(''),tries=$state(0),choice=$state(0),branch=$state(0),combo=$state(0),cone=$state(0)
  let profile=$derived(guide?.profiles.find(p=>p.ids.includes(id)))
  let teams=$derived(guide?.teams.flatMap((t,i)=>{
    const m=t.members.find(m=>guide?.profiles[m.profile]?.ids.includes(id))
    return m?[{...t,index:i,build:m.override??profile?.builds[m.build??0]}]:[]
  })??[])
  let team=$derived(teams[choice-(profile?.builds.length??0)])
  let build=$derived(team?.build??profile?.builds[choice])
  const main=(key:string)=>key==='*'?'其他':optionName(key)
  const title=(sets:Record<string,number>)=>Object.entries(sets).map(([k,n])=>`${data.sets.find(s=>s.id===k)?.name??k} ×${n}`).join(' · ')
  const coneName=(key:string)=>data.cones.find(c=>c.id===key)?.name??key
  $effect(()=>{
    void tries
    const stop=new AbortController()
    error='';guide=undefined;plan=undefined
    lab.api.guides(data.release,stop.signal).then(v=>{if(!stop.signal.aborted)guide=v},e=>{if(!stop.signal.aborted)error=e.message})
    return ()=>stop.abort()
  })
  $effect(()=>{
    if(!guide||!build)return
    const stop=new AbortController()
    error='';plan=undefined;combo=0;cone=0
    lab.api.guide(guide,id,rank,team?{team:team.index}:{build:choice},branch,stop.signal)
      .then(v=>{if(!stop.signal.aborted)plan=v},e=>{if(!stop.signal.aborted)error=e.message})
    return ()=>stop.abort()
  })
  function trial(){
    if(!plan)return
    try{
      const draft=recommend(data,pool,fit,plan,combo)
      const c=plan.build.cones[cone]
      if(c)book.settings[draftKey]={eidolon:rank,cone:{id:c.id,rank:c.rank??1,level:80}}
      book.drafts[draftKey]=draft
      review()
    }catch(e){error=e instanceof Error?e.message:'无法生成试穿'}
  }
</script>
<div class="guide">
  {#if guide && profile && (profile.builds.length || teams.length)}
    <label>养成与配队<select value={choice} onchange={e=>{choice=+e.currentTarget.value;branch=0}}>
      {#each profile.builds as b,i}<option value={i}>{b.name}</option>{/each}
      {#each teams as t,i}<option value={profile.builds.length+i}>配队 · {t.name} {t.tier}</option>{/each}
    </select></label>
    {#if team}<p>{team.members.map(m=>[guide?.profiles[m.profile]?.name,m.config].join(' ')).join(' · ')}</p>
      <small>评级仅在同角色方案间比较。{team.notes.join(' ')}</small>
    {/if}
    {#if build && build.gear.length>1}
      <label>搭配分支<select bind:value={branch}>{#each build.gear as _,i}<option value={i}>方案 {i+1}</option>{/each}</select></label>
    {/if}
  {/if}
  {#if error}<p role="alert">{error}</p><button class="secondary" onclick={()=>{choice=0;branch=0;tries++}}>重新读取攻略</button>
  {:else if guide && !profile}<p>本机攻略尚未收录该角色。</p>
  {:else if guide && !build}<p>本机攻略暂无该角色的养成或配队方案。</p>
  {:else if plan}
    {const b=$derived(plan.build)}
    <h3>{b.name}<small>{b.version}</small></h3>
    {#each [...b.notes,...b.gear[branch]?.conditions??[]] as note}<p>{note}</p>{/each}
    <label>遗器组合<select bind:value={combo}>{#each plan.combinations as item,i}<option value={i}>{title(item.sets)}</option>{/each}</select></label>
    {#if plan.combinations[combo]}<small>{title(plan.combinations[combo].sets)}</small>{/if}
    {#if b.cones.length}
      <label>推荐光锥<select bind:value={cone}>{#each b.cones as c,i}<option value={i}>{coneName(c.id)} · 叠影 {c.rank??1}</option>{/each}<option value={-1}>保留当前光锥</option></select></label>
    {/if}
    <button class="primary" disabled={!plan.combinations[combo]} onclick={trial}>按攻略试穿并预览</button>
    <small>仅试穿指定套装，未指定部位不变。五星 +15、词条中档，优先选取推荐属性；光锥 80 级，未指定叠影时用 1 阶。非个人库存。</small>
    <h3>词条优先级</h3>
    {#each Object.entries(b.mains) as [key,groups]}
      <div class="line"><span>{slots[key]??key}</span><b>{groups.map(group=>group.map(main).join(' / ')).join(' ＞ ')}</b></div>
    {/each}
    <p>副属性 · {b.subText||'暂无推荐'}</p>
    <h3>参考目标 <small>不判定条件是否触发</small></h3>
    {#each b.panel as t}<div class="line"><span>{t.stat} {t.condition}</span><b>{t.value}{t.unit==='%'?'%':''}{t.plus?'+':''}</b></div>{:else}<small>本方案没有数值目标。</small>{/each}
  {:else}<p role="status">正在读取离线攻略…</p>{/if}
</div>
<style>
  .guide{overflow-wrap:anywhere}.guide label{display:grid;gap:6px;color:var(--gold);font-size:14px;margin:12px 0;grid-template-columns:minmax(0,1fr)}
  select,.primary{width:100%;min-width:0}.primary{margin:5px 0 9px}small{line-height:1.65;display:block}.line{display:flex;gap:12px;justify-content:space-between;padding:7px 0;font-size:14px;border-bottom:1px solid #b6dfff1a}.line b{font-weight:500;text-align:right;color:var(--cyan)}
</style>
