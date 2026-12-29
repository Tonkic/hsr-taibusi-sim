<script lang="ts">
  import {onMount,setContext} from 'svelte'
  import type {Workshop} from '../inventory/loadout.ts'
  import type {ApiClient} from '../../api/client.ts'
  import type {Session} from '../../app/session.ts'
  import type {Images} from '../../media/index.ts'
  import Icon from '../../design/Icon.svelte'
  import Sections,{type Section} from '../../design/Sections.svelte'
  import {number} from '../battle/display.ts'
  import Portrait from '../battle/Portrait.svelte'
  type Page=Exclude<Section,'battle'>
  let {session,images,api,start,slot,close,battle,apply}:{session:Session;images:Images;api:ApiClient;start:Page;slot:number;close:()=>void;battle:()=>void;apply:Workshop['apply']}=$props()
  setContext<Workshop>('workshop',{get session(){return session},get api(){return api},get apply(){return apply}})
  let dialog:HTMLDialogElement
  let page=$derived(start), tab=$state(0), entry=$state<string>(), fromActor=$state(false)
  let team=$derived(session.run.states[session.node].party)
  let id=$derived(team[slot].id)
  let member=$derived(team.find(m=>m.id===id)??team[slot])
  let tries=$state(0)
  const controller=new AbortController()
  function load(_attempt:number){return Promise.all([import('./Library.svelte'),api.dossier(session.config.pin,controller.signal)])}
  let pending=$derived(load(tries))
  function go(to:Section){
    if(to==='battle')return battle()
    if(page===to)return
    fromActor=false;entry=undefined;page=to;dialog.scrollTop=0
  }
  function browse(to:'cones'|'relics',key?:string){go(to);entry=key;fromActor=true}
  function back(){if(fromActor) go('card');else close()}
  onMount(()=>{
    const trigger=document.activeElement
    dialog.showModal()
    return ()=>{controller.abort();dialog.close();if(trigger instanceof HTMLElement && trigger.isConnected)trigger.focus({preventScroll:true})}
  })
</script>
<dialog bind:this={dialog} class="archive" aria-label="列车资料库" oncancel={e=>{e.preventDefault();back()}}>
  <header class="libraryTop">
    <h1><Icon name="logo" size={30}/>太卜司</h1>
    <Sections current={page} {go}/>
    <button class="back" aria-label="返回" onclick={back}><span>{fromActor?'返回角色':'返回'}</span><Icon name={fromActor?'arrow':'close'}/></button>
  </header>
  {#await pending}
    <div class="archive-empty" role="status">正在打开本机图鉴…</div>
  {:then [module,data]}
    <module.default {data} {team} {images} {page} bind:id bind:tab {entry} {browse}/>
  {:catch}
    <div class="archive-empty">
      <div class="bio"><Portrait src={images.party.get(member.id)} name={member.name}/><div><h2>{member.name}</h2>{member.cone}</div></div>
      <p>生命 {number(member.current)} / {number(member.hp)}　能量 {number(member.energy)} / {member.energy_cap}</p>
      <p>未能打开与本场版本匹配的本机图鉴。</p><button class="jump" onclick={()=>tries++}>重新读取</button>
    </div>
  {/await}
</dialog>
<style>
  dialog.archive {position:fixed;inset:0;width:100%;height:100dvh;max-height:none;border:0;border-radius:0;overflow-x:hidden;scrollbar-width:thin;background:#10172a;color:var(--ink)}
  .libraryTop{position:sticky;top:0;z-index:5;display:flex;gap:clamp(20px,5vw,100px);padding:0 var(--edge);height:68px;align-items:center;background:linear-gradient(100deg,#111322f7,#101930ed);border-bottom:1px solid #b7b9d636}
  .libraryTop h1{display:flex;align-items:center}.back{margin-left:auto;min-width:44px}.back :global(svg){transform:rotate(180deg)}
  .archive-empty{display:grid;place-content:center;justify-items:center;gap:18px;padding:20px;min-height:70dvh}.bio{width:260px}
  .jump{background:var(--gold);color:#13182b;padding:0 22px}
  @media(max-width:760px){.libraryTop{gap:12px;height:54px}.libraryTop h1,.back span{display:none}}
</style>
