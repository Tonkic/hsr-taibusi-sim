<script lang="ts">
  import {onDestroy} from 'svelte'
  import {ApiError,type ApiClient} from '../../api/client.ts'
  import type {GuideBook,Value} from '../../api/schema.ts'
  import {Requests,type Session} from '../../app/session.ts'
  import {rosterName,sides,type Adopt,type Position} from '../axis/planning.ts'
  import {allocation,guideTeam,type Stock} from './stock.ts'
  let {api,guide,session,stock,borrow,unknown,count,adopt}:{api:ApiClient;guide:GuideBook;session:Session;stock:Stock;borrow:boolean;unknown:boolean;count:'item'|'copy';adopt:Adopt}=$props()
  const gate=new Requests()
  let team=$state(0),cap=$state(8),busy=$state(false),error=$state('')
  let rows=$derived(guide.teams[team].members.map(m=>({...m,p:guide.profiles[m.profile]})))
  let heroes=$derived(rows.find(m=>m.p.ids.length>1)?.p.ids),protagonist=$derived(heroes?.[0])
  let ids=$derived(rows.map(m=>m.p.ids.length>1?protagonist!:m.p.ids[0]))
  let choices=$derived(ids.map(id=>({branch:0,eidolon:stock.characters[id]?.eidolon??0,combination:0})))
  let view=$state.raw<Value<typeof guideTeam>>(),candidate=$state.raw<Position>()
  let side=$derived(session.run.states[session.node].side)
  function clear(){gate.cancel('team');busy=false;candidate=undefined;error='';view=undefined}
  onDestroy(clear)
  $effect(()=>{void borrow;void unknown;void count;clear()})
  function run(assign=false){
    busy=true;error='';candidate=undefined
    const {release,digest}=guide
    const input=assign?{items:stock.relics,cones:stock.cones,borrow,unknown,cap,countBy:count}:undefined
    gate.latest('team',async signal=>{
      const v=await api.tool('/guides/apply',{action:assign?'allocate':'team',team,release,digest,protagonist,input,choices:assign?choices:choices.map(({branch,eidolon})=>({branch,eidolon}))},guideTeam,signal)
      if(v.release!==release||v.digest!==digest||v.members.length!==4||v.members.some((m,i)=>m.id!==ids[i]||m.branch!==choices[i].branch))throw new ApiError('攻略队员或版本不一致')
      if(!assign)return {v}
      const config={...session.config,scope:['upper','lower','third'][side],side:undefined,wave:undefined,target:undefined,goal:'clear',teams:[ids.map(id=>({id}))],countBy:count,cap}
      const members=v.members.map(m=>({id:m.id,cone:m.equipment!.coneIndex,relics:m.equipment!.indexes}))
      const plan=allocation({...session,node:0,config},stock,{members,worn:v.allocation!.worn},borrow,unknown)
      return {v,plan}
    },r=>{view=r.v;candidate=r.plan},m=>error=m,()=>busy=false)
  }
</script>
<fieldset disabled={busy}>
  <select aria-label="攻略队伍" bind:value={team} onchange={clear}>{#each guide.teams as t,i}<option value={i}>{t.tier} · {t.name}</option>{/each}</select>
  {#if heroes}<select aria-label="开拓者" bind:value={protagonist} onchange={clear}>{#each heroes as id}<option>{id}</option>{/each}</select>{/if}
  {#each rows as m,i}
    <label>{m.p.name} · {m.config}<select aria-label={`${m.p.name}分支`} bind:value={choices[i].branch} onchange={()=>{choices[i].combination=0;clear()}}>{#each (m.override??m.p.builds[m.build!]).gear as _,j}<option value={j}>分支 {j+1}</option>{/each}</select></label>
    {#if view}<select aria-label={`${m.p.name}套装`} bind:value={choices[i].combination} onchange={()=>candidate=undefined}>{#each view.members[i].combinations as c,j}<option value={j}>{Object.entries(c.sets).map(([k,n])=>`${k} ×${n}`).join(' + ')}</option>{/each}</select>{/if}
  {/each}
  <button onclick={()=>run()}>预览攻略队伍</button>
  {#if view}
    <label>单队金数上限<input type="number" min="0" max="48" bind:value={cap} oninput={()=>candidate=undefined}/></label>
    <button onclick={()=>run(true)}>按攻略独占分配</button>
    {#if candidate}
      <small>静态方案 · {view.allocation?.gold} 金 · 仅在{sides[side]}试跑，不代表整关通关。</small>
      {#each view.members as m}<p>{rosterName(session,m.id)} · 光锥 #{m.equipment!.coneIndex+1} · 遗器 #{m.equipment!.indexes.map(i=>i+1).join(' / #')}</p>{/each}
      <button onclick={()=>candidate&&adopt(candidate)}>确认单队开局</button>
    {/if}
  {/if}
</fieldset>
{#if busy}<button onclick={clear}>取消计算</button>{/if}
{#if error}<p role="alert">{error}</p>{/if}
