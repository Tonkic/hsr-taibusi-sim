<script lang="ts">
  import {getContext,onMount} from 'svelte'
  import type {Archive,Member,Panel,Profile} from '../../api/schema.ts'
  import {Requests} from '../../app/session.ts'
  import {number} from '../battle/display.ts'
  import {attributes,paths} from '../dossier/labels.ts'
  import {draftId,type Book,type Candidate,type Settings} from './fitting.ts'
  import {buildFor,prepare,type Workshop} from './loadout.ts'
  let {data,actor,team,pool,close}:{data:Archive;actor:Profile;team:Member[];pool:Candidate[];close:()=>void}=$props()
  const book=getContext<Book>('relicBook'), lab=getContext<Workshop>('workshop')
  let live=$derived(team.find(p=>p.id===actor.id)),key=$derived(draftId(team,actor.id))
  let settings=$derived(book.settings[key]??{eidolon:live?.eidolon??0,cone:live?.loadout?.cone??null})
  let cone=$derived(settings.cone)
  let supported=$derived(lab.session.options.roster[actor.id]?.length)
  let elsewhere=$derived(!live && lab.session.run.states.some(s=>s.party.some(p=>p.id===actor.id)))
  let slot=$state(0),panel=$state.raw<Panel>(),error=$state(''),busy=$state(false)
  let pending=$state.raw<ReturnType<typeof prepare>>()
  let dialog:HTMLDialogElement
  const gate=new Requests()
  function edit(value?:Settings){
    gate.cancel('panel');busy=false;panel=undefined;error='';pending=undefined
    if(value)book.settings[key]=value
    else delete book.settings[key]
  }
  function preview(){
    busy=true;error='';panel=undefined
    gate.latest('panel',async signal=>lab.api.panel(buildFor(team,actor.id,pool,book),signal),
      value=>panel=value,message=>error=message,()=>busy=false)
  }
  function confirm(){
    error=''
    try{pending=prepare(lab.session,data,book,live?undefined:{slot,id:actor.id})}
    catch(e){error=e instanceof Error?e.message:'无法读取模拟配装'}
  }
  function back(){if(pending)pending=undefined;else close()}
  onMount(()=>{
    const origin=document.activeElement
    dialog.showModal()
    return ()=>{gate.cancel('panel');dialog.close();if(origin instanceof HTMLElement && origin.isConnected) origin.focus({preventScroll:true})}
  })
</script>
<dialog class="workshop" bind:this={dialog} aria-label="模拟配装" oncancel={e=>{e.preventDefault();back()}}>
  <div class="heading"><h2>{actor.name} · 模拟配装</h2><button onclick={back}>{pending?'返回修改':'返回角色'}</button></div>
  {#if pending}
    <h3>应用配装并重新开局？</h3>
    <p>全部队伍从第 0 步开始。仅在开局成功后清空行动轴，不修改个人库存。</p>
    {#if !live}<p>{actor.name} 将替换 {team[slot].name}。</p>{/if}
    <p>应用出战草稿：{pending.names.join('、')||'沿用当前配置'}</p>
    <button class="primary" onclick={()=>pending&&lab.apply(pending.config,pending.keys)}>确认应用并开局</button>
  {:else}
    <p>沿用遗器试穿和卸下结果。静态预览不计算星魂战斗效果，实际战斗按满练度模拟。</p>
    {#if !live && supported && !elsewhere}
      <label>替换队员<select bind:value={slot}>{#each team as p,i}<option value={i}>{i+1} · {p.name}</option>{/each}</select></label>
    {/if}
    <label>星魂<select value={settings.eidolon} onchange={e=>edit({...settings,eidolon:+e.currentTarget.value})}>
      {#each [0,1,2,3,4,5,6] as rank}<option value={rank}>{rank} 星魂</option>{/each}
    </select></label>
    <label>光锥<select value={cone?.id??''} onchange={e=>edit({...settings,cone:e.currentTarget.value?{id:e.currentTarget.value,level:80,rank:1}:null})}>
      <option value="">不装备光锥</option>
      {#each data.cones as c}<option value={c.id}>{c.name} · {paths[c.path]??c.path}</option>{/each}
    </select></label>
    {#if cone}
      <div class="pair">
        <label>等级<select value={cone.level} onchange={e=>cone && edit({...settings,cone:{...cone,level:+e.currentTarget.value}})}>
          {#each Array(80) as _,i}<option value={80-i}>{80-i}</option>{/each}
        </select></label>
        <label>叠影<select value={cone.rank} onchange={e=>cone && edit({...settings,cone:{...cone,rank:+e.currentTarget.value}})}>
          {#each [1,2,3,4,5] as rank}<option value={rank}>{rank} 阶</option>{/each}
        </select></label>
      </div>
    {/if}
    <div class="tools"><button class="secondary" onclick={preview} disabled={busy}>{busy?'计算中…':'预览面板'}</button>
      {#if book.settings[key]}<button onclick={()=>edit()}>还原光锥和星魂</button>{/if}
    </div>
    {#if panel}
      <section aria-label="后端静态面板">
        <div><small>静态面板</small><small>本场</small><small>模拟</small></div>
        {#each attributes as [field,title]}
          {const pct=$derived(field.startsWith('crit'))}
          <div data-stat={field}><span>{title}</span><span>{live?number(live[field]*(pct?100:1))+(pct?'%':''):'—'}</span><b>{number(panel[field]*(pct?100:1))}{pct?'%':''}</b></div>
        {/each}
        {#if panel.warnings.length}<details><summary>计算说明 · {panel.warnings.length}</summary>{#each panel.warnings as text}<p>{text}</p>{/each}</details>{/if}
      </section>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if !supported}<p>本机战斗模型尚未收录该角色，可单独预览面板。</p>
    {:else if elsewhere}<p>该角色已在另一队出战，请切换到对应队伍后应用。</p>
    {:else}<button class="primary" onclick={confirm}>应用配装并重新开局</button>{/if}
  {/if}
</dialog>
<style>
  .workshop{margin:auto;width:min(470px,94vw);max-height:92dvh;overflow:auto;scrollbar-width:thin;padding:clamp(14px,3vw,26px);color:var(--ink);border:1px solid #7891ac80;border-radius:8px 24px 8px 8px;background:linear-gradient(140deg,#21334e,#101a30 78%);box-shadow:0 14px 80px #040914b0}
  .workshop::backdrop{background:#050d1ebd}
  .heading,.pair,.tools,label{display:flex;gap:10px;align-items:center;justify-content:space-between}
  .heading{border-bottom:1px solid #abc9ee38;padding-bottom:8px}.heading h2{font-size:19px;margin:0}.heading button,.tools button{color:var(--cyan);font-size:14px;flex:none}
  p,details{color:#c2cee3;font-size:14px;line-height:1.65;margin:12px 0}p[role=alert]{color:#ffbbaf}
  label{margin:8px 0;color:#d6e2f5;font-size:14px;flex:1;min-width:0}select{flex:1;min-width:0;max-width:76%;font:inherit;border:1px solid #91acc951;border-radius:5px;background:#101d34;color:var(--ink);padding:0 6px;height:42px}
  section{padding:8px 0;border-block:1px solid #91acc937;margin:12px 0}section div{display:grid;grid-template-columns:1.15fr 1fr 1fr;text-align:right;font-size:14px;line-height:1.95}section div>:first-child{text-align:left}b{color:var(--cyan)}
  .primary{width:100%;margin-top:12px}.tools{flex-wrap:wrap;gap:4px}summary{cursor:pointer}
</style>
