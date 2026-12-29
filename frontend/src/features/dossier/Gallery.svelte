<script lang="ts">
  import type { Archive, Member } from '../../api/schema.ts'
  import Icon from '../../design/Icon.svelte'
  import Portrait from '../battle/Portrait.svelte'
  import Artwork from './Artwork.svelte'
  import Orbit from './Orbit.svelte'
  import RelicIcon,{cover} from './RelicIcon.svelte'
  import ConeInfo from './ConeInfo.svelte'
  import {paths,effectText,label,image,setType,slots} from './labels.ts'
  let {data,team,cones,initial}:{data:Archive;team:Member[];cones:boolean;initial?:string}=$props()
  let query=$state(''), category=$state(''), rarity=$state('')
  let items=$derived(cones ? data.cones.toSorted((a,b)=>b.rarity-a.rarity) : data.sets)
  let filtered=$derived(items.filter(item=>{
    const term=query.trim()
    if('path' in item) return (!category||item.path===category) && (!rarity||item.rarity===+rarity) && [item.id,item.name,item.skill].some(v=>v.includes(term))
    return (!category||item.kind===category) && (item.name.includes(term)||item.id.includes(term)||item.pieces.some(p=>p.name.includes(term)))
  }))
  let active=$derived(filtered.find(item=>item.id===initial)??filtered[0])
  let set=$derived(active&&'pieces' in active ? active : undefined)
  let pieces=$derived(set?.pieces.filter(p=>p.rarity===Math.max(...set.pieces.map(i=>i.rarity)))??[])
  let piece=$derived(pieces[0])
  let list:HTMLDivElement
  $effect(()=>{if(filtered && list)list.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest',inline:'nearest'})})
</script>
<div class="gallery">
  <div class="shelf">
    <div class="shelfTitle"><b>{cones?'光锥图鉴':'遗器图鉴'}</b><small>{filtered.length} / {items.length}</small></div>
    <div class="filters">
      <label class="lookup"><Icon name="search" size={17}/><input type="search" aria-label="图鉴搜索" placeholder={cones?'光锥 / 技能':'套装 / 部件'} bind:value={query}/></label>
      <select aria-label={cones?'命途':'套装类型'} bind:value={category}>
        <option value="">{cones?'全部命途':'全部类型'}</option>
        {#each Object.entries(cones?paths:{cavern:'隧洞遗器',planar:'位面饰品'}) as [key,value]}<option value={key}>{value}</option>{/each}
      </select>
      {#if cones}<select aria-label="稀有度" bind:value={rarity}><option value="">星级</option>{#each [5,4,3] as n}<option value={String(n)}>{n} 星</option>{/each}</select>{/if}
    </div>
    <div class={['catalog',{cards:cones}]} bind:this={list}>
      {#each filtered as item (item.id)}
        <button aria-label={item.name} aria-pressed={active===item} title={item.name} onclick={()=>active=item}>
          {#if 'path' in item}
            <Portrait name={item.name} src={image(item.thumb)} lazy/>
            <small class={{four:item.rarity===4,three:item.rarity===3}}>{'★'.repeat(item.rarity)}</small>
          {:else}
            {#if item.pieces.length}<RelicIcon piece={cover(item)} size={32}/>{/if}
          {/if}
          <span>{item.name}</span>
        </button>
      {/each}
    </div>
  </div>
  {#if active}
    {#key active.id}
      {#if 'path' in active}
        <div class="showcase"><Artwork hash={active.art} name={active.name} card/></div>
        <section class="readout"><ConeInfo cone={active} wearers={team.filter(m=>m.loadout?.cone?.id===active.id).map(m=>m.name)}/></section>
      {:else if set && piece}
        <div class="showcase"><Orbit {pieces} selected={piece.slot} name={set.name} select={slot=>piece=pieces.find(p=>p.slot===slot)!}/></div>
        <section class="readout">
          <div class="eyebrow">{setType(set)}<strong>{'★'.repeat(piece.rarity)}</strong></div>
          <h2>{set.name}</h2>
          <h3>套装属性</h3>
          {#each set.bonuses as _,i}<p class="effect"><strong>{(i+1)*2} 件</strong>　{effectText(set,i)}</p>{/each}
          <small>{set.kind==='cavern'?'集齐对应件数后，条件效果仍需满足触发要求。':'仅供查阅，部分套装只收录了静态加成。'}</small>
          <h3>套装部件</h3>
          {#each pieces as part}
            <button class="skillLine" aria-pressed={piece.id===part.id} onclick={()=>piece=part}><RelicIcon piece={part} size={32}/><small>{slots[part.slot]}</small>{part.name}</button>
          {/each}
          <p>可选主属性　{data.mainAffixes[piece.mainGroup]?.map(a=>label(a.property)).join('、')||'—'}</p>
        </section>
      {/if}
    {/key}
  {:else}
    <div class="archive-empty">没有匹配的条目<button class="jump" onclick={()=>{query='';category='';rarity=''}}>清除筛选</button></div>
  {/if}
</div>
