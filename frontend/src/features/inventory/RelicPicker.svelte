<script lang="ts">
  import {getContext,onMount} from 'svelte'
  import type {Archive,Profile} from '../../api/schema.ts'
  import type {Images} from '../../media/index.ts'
  import Icon from '../../design/Icon.svelte'
  import Portrait from '../battle/Portrait.svelte'
  import RelicIcon from '../dossier/RelicIcon.svelte'
  import RollBadge from './RollBadge.svelte'
  import AffixEditor from './AffixEditor.svelte'
  import {preset,valid} from './tuning.ts'
  import type {Choice,Item} from './fitting.ts'
  import {label,slots,effectText} from '../dossier/labels.ts'
  import {change,clearFilters,compare,details,mains,undo,value,type Book,type Candidate,type Fitting} from './fitting.ts'
  import './picker.css'
  let {data,images,actor,pool,equipped,fit,save,slot=$bindable(),close}:{
    data:Archive;images:Images;actor:Profile;pool:Candidate[];equipped:Candidate[];fit:Fitting
    save:(fit:Fitting)=>void;slot:string;close:()=>void
  }=$props()
  const book=getContext<Book>('relicBook')
  const order=Object.keys(slots)
  let dialog:HTMLDialogElement, list:HTMLDivElement, panel=$state<HTMLDivElement>()
  let comparing=$state(false)
  let filters=$derived(book.filters[slot]??clearFilters())
  let available=$derived(pool.filter(c=>c.piece.slot===slot))
  let original=$derived(available.find(c=>c.owner?.id===actor.id))
  let current=$derived(equipped.find(c=>c.piece.slot===slot))
  let properties=$derived([...new Set(available.flatMap(c=>mains(data,c).map(a=>a.property)))])
  let filtered=$derived(available.filter(c=>{
    if(filters.source&&filters.source!==(c.owner?'team':'guide'))return false
    if(filters.main&&!mains(data,c).some(a=>a.property===filters.main))return false
    return [c.set.name,c.piece.name,c.owner?.name,c.piece.id].some(s=>s?.includes(filters.query.trim()))
  }))
  let source=$derived(filtered.find(c=>c.key===current?.key)??filtered[0])
  let saved=$derived(source&&source.key===current?.key&&current.custom?current.item:undefined)
  let initial=$derived(source?preset(data,source,filters.main||(current?mains(data,current)[0]?.property:'')):undefined)
  let draft=$derived(saved??(source?.owner?undefined:initial))
  let picked=$derived(source&&draft?{...source,item:draft,custom:true}:source)
  let same=$derived(!!picked&&picked.key===current?.key&&JSON.stringify(picked.item)===JSON.stringify(current.item))
  let ready=$derived(!!picked&&(draft?valid(data,picked,draft):!!picked.item))
  function update(next:Item){draft=next}
  let count=$derived(equipped.filter(c=>c.set.id===picked?.set.id).length)
  let after=$derived(count+(current?.set.id===picked?.set.id?0:1))
  const icons:Record<string,string>={HP:'heart',Attack:'basic',Defence:'guard',Speed:'Wind',CriticalChance:'target',CriticalDamage:'bolt'}
  function icon(property:string){return icons[property.replace(/Delta|AddedRatio|Base/g,'')]??'skill'}
  function cycle(step:number){slot=order[(order.indexOf(slot)+step+order.length)%order.length]}
  function keydown(e:KeyboardEvent){
    if(e.isComposing||e.keyCode===229||e.repeat||e.altKey||e.ctrlKey||e.metaKey||e.shiftKey||
      e.defaultPrevented||(e.target instanceof Element&&e.target.closest('input,select,textarea,[contenteditable]')))return
    const k=e.key.toLowerCase()
    if(k==='q'||k==='e'){e.preventDefault();cycle(k==='q'?-1:1)}
  }
  function apply(choice:Choice){save(change(fit,slot,choice,original));comparing=false}
  function back(){dialog.close();close()}
  function cancel(e:Event){e.preventDefault();if(comparing)comparing=false;else back()}
  onMount(()=>{const modal=dialog;modal.showModal();return ()=>modal.close()})
  $effect(()=>{if(source&&panel)panel.scrollTop=0})
  $effect(()=>{
    if(!picked||same||!current)comparing=false
  })
  $effect(()=>{
    if(filtered&&list){
      list.scrollTop=0;list.scrollLeft=0
      list.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest',inline:'nearest'})
    }
  })
</script>
<svelte:window onkeydown={keydown}/>
<dialog class="picker" aria-label="遗器选择" bind:this={dialog} oncancel={cancel}>
  <header>
    <button class="return" aria-label="返回遗器总览" onclick={back}><Icon name="arrow"/>遗器</button>
    <h2>{actor.name}</h2><span>试穿不影响本场战斗</span>
    <button class="undo" disabled={!fit.undo.length} onclick={()=>save(undo(fit))}><Icon name="reset" size={17}/>撤销</button>
  </header>
  <div class="pickBody">
    <section class="pickShelf" aria-label="遗器候选">
      <div class="parts" role="group" aria-label="遗器部位">
        <button class="cycle" aria-label="上个部位" onclick={()=>cycle(-1)}><kbd>Q</kbd></button>
        {#each order as key}<button aria-pressed={slot===key} data-part={key} onclick={()=>slot=key}>{slots[key]}</button>{/each}
        <button class="cycle" aria-label="下个部位" onclick={()=>cycle(1)}><kbd>E</kbd></button>
      </div>
      <div class="pickFilters">
        <label><Icon name="search" size={16}/><input aria-label="搜索遗器" placeholder="套装 / 部件 / 角色" value={filters.query} oninput={e=>book.filters[slot]={...filters,query:e.currentTarget.value}}/></label>
        <select aria-label="遗器来源" value={filters.source} onchange={e=>book.filters[slot]={...filters,source:e.currentTarget.value as typeof filters.source}}>
          <option value="">全部来源</option><option value="team">队伍装备</option><option value="guide">图鉴样品</option>
        </select>
        {#if properties.length>1}
          <select aria-label="主属性筛选" value={filters.main} onchange={e=>book.filters[slot]={...filters,main:e.currentTarget.value}}>
            <option value="">主属性</option>{#each properties as key}<option value={key}>{label(key)}</option>{/each}
          </select>
        {/if}
      </div>
      <div class="pickList" bind:this={list}>
        {#each ['队伍装备','图鉴样品'] as group,i}
          {const entries=$derived(filtered.filter(c=>i?!c.owner:!!c.owner))}
          {#if entries.length}
            <div class="pickGroup"><b>{group}</b><small>{entries.length} 件</small></div>
            {#each entries as c (c.key)}
              <button class="tile" data-key={c.key} aria-label={`${c.piece.name} · ${c.owner?.name??group}${c.item?` +${c.item.level}`:''}`} title={`${c.set.name} · ${c.piece.name}`} aria-pressed={c.key===picked?.key} onclick={()=>source=c}>
                <span class="medal"><RelicIcon piece={c.piece}/></span>
                {#if c.owner}<Portrait name={c.owner.name} src={images.party.get(c.owner.id)}/>{/if}
                {#if c.key===current?.key}<span class="worn">✓</span>{/if}
                <span class="tag">{#if c.item}{c.owner?.name} <b>+{c.item.level}</b>{:else}{c.piece.name.split('的')[0]}{/if}</span>
              </button>
            {/each}
          {/if}
        {/each}
      </div>
    </section>
    {#if picked}
      <div class="relicStage">
        <div class="bezel"><RelicIcon piece={picked.piece}/></div>
        <b>{picked.item?`+${picked.item.level}`:'图鉴样品'}</b>
      </div>
      <div class="pickInfo" bind:this={panel}>
        <div class="pickMeta">{slots[slot]}　<strong>{'★'.repeat(picked.piece.rarity)}</strong>
          <button aria-pressed={comparing} disabled={!current||same} onclick={()=>comparing=!comparing}>对比</button>
        </div>
        <h2>{picked.piece.name}</h2>
        <p class="origin">{picked.owner?`${picked.owner.name} · 队伍装备${picked.owner.source?`（${picked.owner.source}）`:''}`:'图鉴样品'}{draft?' · 自定义试穿':''}{same?'　/　当前搭配':''}</p>
        {#if comparing&&current&&!same}
          <div class="pairNames"><span>当前 · {current.custom?'自定义':current.owner?.name}<b>{current.piece.name}</b></span><span>候选 · {draft?'自定义':picked.owner?.name}<b>{picked.piece.name}</b></span></div>
          {#if current.item&&picked.item}
            <div class="comparison"><small>属性</small><small>当前</small><small>候选</small><small>差值</small>
              {#each compare(data,current,picked) as row}
                <span>{label(row.property)}</span>
                <span>{row.before} <RollBadge hits={row.beforeHits}/></span>
                <b>{row.after} <RollBadge hits={row.afterHits}/></b>
                <span class={{up:(row.delta??0)>0,down:(row.delta??0)<0}}>{row.delta==null?'—':row.delta===0?'＝':(row.delta>0?'+':'')+value(row.property,row.delta)}</span>
              {/each}
            </div>
          {:else}
            {#each [current,picked] as c,i}<p class="possible">{i?'候选':'当前'} · {c.item?'主属性':'可选主属性'}：{c.item?`${label(details(data,c)[0].property)} ${details(data,c)[0].text}`:mains(data,c).map(a=>label(a.property)).join('、')}</p>{/each}
            <small>样品没有实际词条，无法计算差值。</small>
          {/if}
        {:else if draft}
          <AffixEditor {data} candidate={picked} item={draft} {update}/>
          <div class="editTools">
            <button onclick={()=>draft=initial}>重置词条</button>
            {#if source.owner}<button onclick={()=>draft=undefined}>查看原件</button>{/if}
          </div>
        {:else if picked.item}
          {#each details(data,picked) as row,i}
            <div class={['affix',{mainStat:i===0}]}>
              <Icon name={icon(row.property)} size={18}/>{label(row.property)}<RollBadge hits={row.hits}/><b>{row.text}</b>
            </div>
          {/each}
          {#if !picked.item.subs.length}<small>没有副属性记录</small>{/if}
          {#if initial}<div class="editTools"><button onclick={()=>draft=initial}>自定义词条</button></div>{/if}
        {:else}
          <div class="rangeTitle">可选主属性 <small>+0 至 +{picked.piece.maxLevel}</small></div>
          {#each mains(data,picked) as a}
            <div class="affix range">{label(a.property)}<b>{value(a.property,a.base)} → {value(a.property,a.base+picked.piece.maxLevel*a.step)}</b></div>
          {/each}
          <small>仅展示成长范围，无实际强化和副属性记录。</small>
        {/if}
        <h3>套装效果 <small>{count===after?`当前 ${count} 件`:`换上后 ${count} → ${after} 件`}</small></h3>
        <strong>{picked.set.name}</strong>
        {#each picked.set.bonuses as _,i}
          {const n=(i+1)*2}
          <p class={['threshold',{up:after>=n}]}><span>{after>=n?'✓':'○'}</span>{n} 件套：{effectText(picked.set,i)}</p>
        {/each}
        {#if current&&current.set.id!==picked.set.id}
          {const previous=$derived(equipped.filter(c=>c.set.id===current?.set.id).length)}
          <p class="lost">{current.set.name}　{previous} → {previous-1} 件{current.set.bonuses[previous/2-1]?`，失去 ${previous} 件套`:''}</p>
        {/if}
      </div>
      <footer>
        <div role="status">当前{slots[slot]}：{current?.piece.name??'空槽'}{fit.changes[slot]!==undefined?' · 试穿':''}</div>
        <button disabled={!current} onclick={()=>apply(null)}>卸下</button>
        <button class="wear" disabled={same||!ready} onclick={()=>apply(draft?{key:picked.key,item:draft}:picked.key)}>{same?'已选用':!ready?'请补全词条':current?.key===picked.key?'更新试穿':current?'更换试穿':'试穿'}</button>
      </footer>
    {:else}
      <div class="noMatch">没有符合条件的{slots[slot]}遗器<button onclick={()=>book.filters[slot]=clearFilters()}>清除筛选</button></div>
    {/if}
  </div>
</dialog>
