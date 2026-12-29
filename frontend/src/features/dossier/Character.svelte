<script lang="ts">
  import type { Archive, Member, Profile } from '../../api/schema.ts'
  import type { Images } from '../../media/index.ts'
  import Icon from '../../design/Icon.svelte'
  import Portrait from '../battle/Portrait.svelte'
  import { number,elements } from '../battle/display.ts'
  import { attributes, paths, effectText, slots, label } from './labels.ts'
  import Artwork from './Artwork.svelte'
  import ConeInfo from './ConeInfo.svelte'
  import TraceMap from './TraceMap.svelte'
  import TraceInfo from './TraceInfo.svelte'
  import Orbit from './Orbit.svelte'
  import RelicIcon from './RelicIcon.svelte'
  import RollBadge from '../inventory/RollBadge.svelte'
  import {getContext,tick} from 'svelte'
  import RelicPicker from '../inventory/RelicPicker.svelte'
  import BuildEditor from '../inventory/BuildEditor.svelte'
  import SkillData from './SkillData.svelte'
  import Guide from './Guide.svelte'
  import {draftId} from '../inventory/fitting.ts'
  import type {Workshop} from '../inventory/loadout.ts'
  const lab=getContext<Workshop>('workshop')
  let editing=$state(false)
  import {candidates,details,emptyFit,outfit,undo,type Book,type Fitting} from '../inventory/fitting.ts'
  let {data,team,images,id=$bindable(),tab=$bindable(),browse}:{data:Archive;team:Member[];images:Images;id:string;tab:number;browse:(section:'cones'|'relics',id?:string)=>void}=$props()
  const tabs=['详情','光锥','行迹','遗器','星魂']
  let search=$state(''), onlyTeam=$state(false), mode=$state('属性')
  let strip:HTMLDivElement
  let roster=$derived([...team.map(m=>data.characters.find(c=>c.id===m.id)).filter((c):c is Profile=>!!c),
    ...data.characters.filter(c=>!team.some(m=>m.id===c.id))])
  let matches=$derived(roster.filter(c=>(!onlyTeam||team.some(m=>m.id===c.id)) &&
    [c.name,c.id,paths[c.path],elements[c.element]].some(v=>v?.includes(search.trim()))))
  let actor=$derived(matches.find(c=>c.id===id)??matches[0])
  let live=$derived(team.find(m=>m.id===actor?.id))
  let gear=$derived(live?.loadout)
  let cone=$derived(data.cones.find(c=>c.id===gear?.cone?.id))
  let stats=$derived(live??actor?.base)
  let actual=$derived(live?{...live,...live.effective}:undefined)
  let trace=$derived(actor?.traces[0]),soul=$derived(actor?.souls[0])
  const book=getContext<Book>('relicBook')
  let picking=$state(false)
  let pool=$derived(candidates(data.sets,team))
  let draftKey=$derived(draftId(team,actor?.id))
  let rank=$derived(book.settings[draftKey]?.eidolon??live?.eidolon??0)
  let fit=$derived(book.drafts[draftKey]??emptyFit())
  let fitting=$derived(Object.keys(fit.changes).length>0)
  let equipped=$derived(outfit(pool,actor.id,fit.changes))
  function save(next:Fitting){book.drafts[draftKey]=next}
  async function returnToOrbit(){
    picking=false
    await tick()
    strip.closest('.library')?.querySelector<HTMLButtonElement>(`.dressed [data-slot="${selectedSlot}"]`)?.focus({preventScroll:true})
  }
  let gearSets=$derived([...new Set(equipped.map(e=>e.set))])
  let selectedSlot=$derived(pool.find(c=>c.owner?.id===actor?.id&&c.owner)?.piece.slot??'HEAD')
  let focus=$derived(equipped.find(e=>e.piece.slot===selectedSlot))
  let levels=$derived(Object.fromEntries(equipped.flatMap(e=>e.item?[[e.item.id,e.item.level]]:[])))
  function choose(value:string){id=value;mode='属性'}
  function filter(){strip.scrollLeft=0}
  function move(direction:number){strip.scrollBy({left:direction*strip.clientWidth*.8})}
  $effect(()=>{if(strip && actor) strip.querySelector('[aria-pressed=true]')?.scrollIntoView({inline:'nearest',block:'nearest'})})
</script>
<div class="rosterbar">
  <label class="lookup"><Icon name="search" size={18}/><input type="search" placeholder="角色 / 命途 / 属性" aria-label="查找角色" bind:value={search} oninput={filter}/></label>
  <button class="squad" aria-pressed={onlyTeam} onclick={()=>{onlyTeam=!onlyTeam;filter()}}>仅队伍</button>
  <button class="prev" aria-label="向前浏览角色" onclick={()=>move(-1)}><Icon name="arrow"/></button>
  <div class="strip" bind:this={strip}>
    {#each matches as c (c.id)}
      <button class={{legend:c.rarity===5}} aria-label={`${c.name} ${paths[c.path]}`} title={`${c.name} · ${paths[c.path]}`} aria-pressed={c===actor} onclick={()=>choose(c.id)}>
        <Portrait src={images.party.get(c.id)} name={c.name} lazy/>
        {#if team.some(m=>m.id===c.id)}<i></i>{/if}
      </button>
    {/each}
  </div>
  <button class="next" aria-label="向后浏览角色" onclick={()=>move(1)}><Icon name="arrow"/></button>
  <small>{matches.length} 名</small>
</div>
{#if actor}
  <div class="character">
    <div class="rail" role="group" aria-label="角色分栏">
      {#each tabs as name,i}<button aria-pressed={tab===i} onclick={()=>{tab=i;mode='属性'}}><i style:background-position={`${i*25}% 0%`}></i>{name}</button>{/each}
    </div>
    <div class="showcase">
      {#if tab===1 && cone}
        <Artwork hash={cone.art} name={cone.name} card/>
      {:else if tab===2}
        <TraceMap {actor} bind:trace/>
      {:else if tab===3}
        <Orbit pieces={equipped.map(e=>e.piece)} selected={selectedSlot} name={actor.name} {levels} select={slot=>{selectedSlot=slot;picking=true}}/>
        {#if picking}
          <RelicPicker {data} {images} {actor} {pool} {equipped} {fit} {save} bind:slot={selectedSlot} close={returnToOrbit}/>
        {/if}
      {:else}
        <Artwork hash={actor.art} name={actor.name}/>
      {/if}
    </div>
    {#key `${actor.id}:${tab}`}
      <section class="readout" aria-label={tabs[tab]}>
        {#if !lab.api.demo}
          <button class="configure" onclick={()=>editing=true}>{fitting||book.settings[draftKey]?'预览并应用配装':'角色与配装设置'} <Icon name="arrow" size={16}/></button>
          {#if editing}<BuildEditor {actor} {data} {team} {pool} close={()=>editing=false}/>{/if}
        {/if}
        {#if tab===1 && cone}
          <ConeInfo {cone} rank={gear?.cone?.rank} level={gear?.cone?.level}/>
          <button class="jump" onclick={()=>browse('cones',cone.id)}>查看光锥图鉴 <Icon name="arrow"/></button>
        {:else}
          <div class="eyebrow"><span class={actor.element}><Icon name={actor.element}/>{elements[actor.element]}　/　{paths[actor.path]}</span><strong>{'★'.repeat(actor.rarity)}</strong></div>
          <h2>{actor.name}</h2>
          {#if tab===0}
            <div class="pills" role="group" aria-label="详情分类">
              {#each ['属性',...(live?['战斗']:[]),'技能',...(lab.api.demo?[]:['攻略'])] as group}
                <button aria-pressed={mode===group} onclick={()=>mode=group}>{group}</button>
              {/each}
            </div>
            {#if mode==='攻略'}
              <Guide {data} {pool} {draftKey} {fit} {rank} id={actor.id} review={()=>{tab=3;editing=true}}/>
            {:else if mode==='技能'}
              {#if !lab.api.demo}<SkillData id={actor.id} release={data.release} {rank}/>{/if}
              {#each actor.traces.filter(t=>t.kind) as t}
                <button class="skillLine" onclick={()=>{trace=t;tab=2}}><small>{t.kind}</small>{t.name}<Icon name="arrow" size={16}/></button>
              {/each}
            {:else}
              <div class="caption">{live?`${lab.session.config.worn?'模拟':live.source??'队伍'}装备 · ${mode==='战斗'?'战斗中':'面板'}属性`:'图鉴 · Lv. 1 初始属性'}</div>
              {#each attributes as [key,title,icon]}
                {const v=$derived(mode==='战斗'&&actual?actual[key]:stats[key])}
                <div class="stat"><Icon name={icon} size={18}/>{title}<b>{key.startsWith('crit')?number(v*100,1)+'%':number(v,1)}</b></div>
              {/each}
              {#if live}
                <div class="stat"><Icon name="bolt" size={18}/>{live.mechanics?.gauge||'能量'}<b>{number(live.energy,1)} / {live.energy_cap}</b></div>
                {#if mode==='战斗'}<div class="stat">当前生命<b>{number(live.current)}</b></div>{/if}
                {#if mode==='战斗' && live.mechanics}
                  {const m=$derived(live.mechanics)}
                  {#each [['护盾',m.shield],['专属计数',m.points],['形态',m.phase],['累计',m.bank],['剩余次数',m.charges],['冷却',m.cooldown],['好活当赏',m.applause]] as [title,n]}
                    {#if n}<div class="stat">{title}<b>{number(Number(n),3)}</b></div>{/if}
                  {/each}
                  {#if m.elation}<div class="stat">战中欢愉度<b>{number(m.elation*100)}%</b></div>{/if}
                  {#if m.effectiveApplause!=null && m.effectiveApplause!==m.applause}<div class="stat">有效好活当赏<b>{m.effectiveApplause}</b></div>{/if}
                  {#if m.extraTurn}<p>额外回合</p>{/if}
                  {#if m.partner}<div class="stat">关联队员<b>{team.find(x=>x.id===m.partner)?.name??m.partner}</b></div>{/if}
                  {#if m.mark}<div class="stat">标记<b>{m.mark}</b></div>{/if}
                  {#if m.companionEta!=null}<div class="stat">伙伴行动<b>{m.companionEta} AV</b></div>{/if}
                  {#if m.deadlineEta!=null}<div class="stat">状态到期<b>{m.deadlineEta} AV</b></div>{/if}
                  {#if m.revived}<p>已触发复活</p>{/if}
                {/if}
                {#if live.resourceInfo}
                  {const r=$derived(live.resourceInfo)}
                  <div class="stat">{r.label}<b>{r.value} / {r.cap}</b></div>
                  {#if r.summon}<p>{r.summon.name} · 速度 {r.summon.speed} · 剩余 {r.summon.eta??'—'} AV</p>{/if}
                {/if}
                <button class="jump" onclick={()=>tab=1}><Icon name="cone"/>{live.cone}<Icon name="arrow" size={17}/></button>
              {/if}
            {/if}
          {:else if tab===2 && trace}
            {#key trace.id}<TraceInfo {actor} {live} bind:trace/>{/key}
          {:else if tab===3}
            <div class="equipment">
              {#if fitting||fit.undo.length}
                <div class="trial"><strong>{fitting?'试穿中':'原搭配'}</strong><button onclick={()=>save(undo(fit))} disabled={!fit.undo.length}>撤销</button>
                  {#if fitting}<button onclick={()=>save(emptyFit())}>恢复原搭配</button>{/if}
                </div>
              {/if}
              {#if fitting&&live}<small>以下面板为本场数值，未计入试穿。</small>{/if}
              {#if live}
                {#each attributes.slice(0,3) as [key,title,icon]}
                  <div class="stat"><Icon name={icon} size={17}/>{title}<b>{number(live[key],1)}</b></div>
                {/each}
              {/if}
              <h3>{slots[selectedSlot]} <strong>{focus?.item?`+${focus.item.level}`:focus?'图鉴样品':'—'}</strong></h3>
              {#if focus}
                <h2 class="detailName"><RelicIcon piece={focus.piece} size={36}/>{focus.piece.name}</h2>
                {#if focus.item}
                  {const stats=$derived(details(data,focus))}
                  {#if focus.custom}<small>{focus.owner?`${focus.owner.name}的装备副本`:'图鉴样品'} · 自定义试穿</small>
                  {:else if focus.owner?.id!==actor.id}<small>试穿来源：{focus.owner?.name} · 队伍装备</small>{/if}
                  <div class="stat">主属性<b>{label(stats[0].property)} {stats[0].text}</b></div>
                  <div class="subStats" role="group" aria-label="副属性">
                    {#each stats.slice(1) as s}
                      <div>{label(s.property)}<RollBadge hits={s.hits}/><b>{s.text}</b></div>
                    {:else}<small>没有副属性记录</small>{/each}
                  </div>
                {:else}<p>图鉴样品，仅预览部件与套装件数。</p>{/if}
              {:else}
                <p>{fit.changes[selectedSlot]===null?'试穿中已卸下此部位。':!gear?'没有该角色的配装记录。':gear.relics.length!==pool.filter(c=>c.owner?.id===actor.id).length?'本机图鉴没有匹配的部件资料。':'此部位未装备遗器。'}</p>
              {/if}
              <h3>套装效果 <small>{fitting?`试穿 ${equipped.length} / 6`:gear?`已装备 ${gear.relics.length} / 6`:'暂无配装'}</small></h3>
              {#each gearSets as set}
                {const count=$derived(equipped.filter(e=>e.set===set).length)}
                <button class="skillLine" onclick={()=>browse('relics',set.id)}>{set.name} ×{count}<Icon name="arrow" size={16}/></button>
                {#each set.bonuses as _,i}
                  {const needed=(i+1)*2}
                  <div class={['tier',{met:count>=needed}]}><span aria-label={count>=needed?'件数已达标':'件数不足'}>{count>=needed?'✓':'○'}</span>{needed} 件套：{effectText(set,i)}</div>
                {/each}
              {:else}
                <button class="jump" onclick={()=>browse('relics')}>浏览遗器图鉴 <Icon name="arrow"/></button>
              {/each}
            </div>
          {:else if tab===4 && soul}
            <h3>星魂同调 <small>{live?.eidolon!=null?`当前 ${live.eidolon} / 6`:'图鉴说明'}</small></h3>
            {#if live?.coverage?.missing?.length}<p>本场尚未完整覆盖星魂：{live.coverage.missing.join('、')}</p>{/if}
            <div class="pills souls" role="group" aria-label="星魂层数">
              {#each actor.souls as item}<button aria-label={`第 ${item.rank} 星魂`} aria-pressed={soul===item} onclick={()=>soul=item}>{item.rank}</button>{/each}
            </div>
            <h2 class="detailName">{soul.name}</h2><p class="effect">{soul.description||'本机暂无星魂说明。'}</p>
          {:else}
            <p>没有该角色的{tab===1?'光锥':'遗器'}装备记录。</p>
            <button class="jump" onclick={()=>browse(tab===1?'cones':'relics')}>浏览{tabs[tab]}图鉴 <Icon name="arrow"/></button>
          {/if}
        {/if}
      </section>
    {/key}
  </div>
{:else}
  <div class="archive-empty">没有匹配的角色<button class="jump" onclick={()=>{search='';onlyTeam=false}}>显示全部角色</button></div>
{/if}
<style>
  .configure{width:100%;border:1px solid #efcd8659;background:linear-gradient(110deg,#b8904826,#b8904808);font-size:15px;justify-content:space-between;color:var(--gold);padding:0 14px;margin-bottom:12px;border-radius:4px 14px 4px 4px}
  .trial{display:flex;align-items:center;gap:14px;border-block:1px solid #dfbd7e66}.trial button{color:var(--cyan);font-size:14px}.trial strong{margin-right:auto}
  .equipment .stat{min-height:32px;padding-block:2px}
  .subStats{display:grid;grid-template-columns:repeat(auto-fit,minmax(134px,1fr));gap:5px 12px;margin:8px 0}
  .subStats div{display:flex;align-items:center;gap:4px;color:#d7e2f5;font-size:14px;min-height:24px}
  .subStats b{margin-left:auto;color:var(--ink);font-weight:600}
  .equipment .tier{display:flex;align-items:baseline;gap:8px;line-height:1.65;color:#b4c1d7;margin:5px 0}
  .tier span{flex:none;min-width:18px;text-align:center}
  .equipment .met{color:#7de9db}.met span{border:1px solid;border-radius:50%;line-height:16px;font-size:13px}
  .readout .equipment h3{margin:15px 0 5px}
  .readout .equipment .detailName{display:flex;align-items:center;gap:9px;margin:8px 0;font-size:19px}
  .readout .equipment p{margin:6px 0;font-size:14px;line-height:1.65}
  .readout .equipment .skillLine{color:var(--gold);padding-inline:0;background:none;min-height:39px;border:0;font-size:16px;font-weight:600}
</style>
