<script module lang="ts">
  import type {RelicSet} from '../../api/schema.ts'
  import {slots} from './labels.ts'
  type Piece=RelicSet['pieces'][number]
  export function cover(set:RelicSet){
    return set.pieces.find(piece=>piece.art)??set.pieces[0]
  }
</script>
<script lang="ts">
  let {piece,size}:{piece:Piece;size?:number}=$props()
  let failed=$state<string>()
  let source=$derived(piece.art && piece.art!==failed?`/dossier/relic/${piece.art}.png`:null)
</script>
<i class="relic-art" aria-hidden="true" data-piece={piece.id} data-art={source?'official':'missing'}
   style:width={size?`${size}px`:'96%'} style:height={size?`${size}px`:'96%'}>
  {#if source}
    {#key source}<img src={source} alt="" draggable="false" loading={size?'lazy':'eager'} onerror={()=>failed=piece.art??undefined}/>{/key}
  {:else}
    {size?'—':slots[piece.slot]}
  {/if}
</i>
<style>
  .relic-art{position:relative;display:inline-grid;place-items:center;flex:none;vertical-align:middle;pointer-events:none;font-style:normal;font-size:clamp(11px,3cqw,16px);white-space:nowrap}
  /* The official 100px and 300px cards both include a baked-in rating strip.
     Fit the part above it inside the bezel without clipping the separate level label. */
  [data-art=official]{overflow:hidden;border-radius:50%;isolation:isolate;background:linear-gradient(#935b53 10%,#a47358 45%,#d5af76 86%)}
  img{
    position:absolute;left:6%;top:12%;width:88%;height:88%;object-fit:contain;
    mask-image:linear-gradient(transparent,#000 3% 81%,transparent 85%),linear-gradient(90deg,transparent,#000 3% 97%,transparent);
    mask-composite:intersect;
  }
  [data-art=official]::after{
    content:'';position:absolute;inset:0;border-radius:inherit;box-shadow:inset 0 0 0 1px #ffe3ae99;
    background:radial-gradient(circle closest-side,transparent 76%,#4d253427 93%,#21172a95);
  }
</style>
