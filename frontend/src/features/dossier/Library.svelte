<script lang="ts">
  import type {Archive,Member} from '../../api/schema.ts'
  import type {Images} from '../../media/index.ts'
  import Character from './Character.svelte'
  import Gallery from './Gallery.svelte'
  import './library.css'
  let {data,team,images,page,id=$bindable(),tab=$bindable(),entry,browse}:{data:Archive;team:Member[];images:Images;page:'card'|'cones'|'relics';id:string;tab:number;entry?:string;browse:(section:'cones'|'relics',id?:string)=>void}=$props()
  import {setContext} from 'svelte'
  import {interpolate} from './traceText.ts'
  setContext('traceNotes',(key:string,values:number[])=>interpolate(data.notes?.[key],values))
</script>
<div class={['library',{withDeck:page==='card'&&tab===0}]} style="--sky:url('/dossier/sky.webp');--deck:url('/dossier/deck.webp');--glyphs:url('/dossier/dossier-icons.webp')">
  {#if page==='card'}
    <Character {data} {team} {images} bind:id bind:tab {browse}/>
  {:else}
    {#key page}<Gallery {data} {team} cones={page==='cones'} initial={entry}/>{/key}
  {/if}
</div>
