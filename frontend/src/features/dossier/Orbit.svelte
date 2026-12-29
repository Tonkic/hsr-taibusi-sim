<script lang="ts">
  import type {RelicSet} from '../../api/schema.ts'
  import {slots} from './labels.ts'
  import RelicIcon from './RelicIcon.svelte'
  let {pieces,selected,select,name,levels}:{pieces:RelicSet['pieces'];selected:string;select:(slot:string)=>void;name:string;levels?:Record<string,number>}=$props()
  const positions:Record<string,number[]>={HEAD:[23,18],HAND:[18,72],BODY:[77,78],FOOT:[82,24],NECK:[53,67],OBJECT:[47,29]}
  let order=$derived(levels?Object.keys(slots):pieces.map(p=>p.slot))
  let pair=$derived(!levels&&order.length===2)
</script>
<div class={['orbit',{pair,dressed:!!levels}]} role="group" aria-label={`${name} · ${levels?'遗器六部位':'套装部件'}`}>
  <svg class="rings" viewBox="0 0 100 100" aria-hidden="true">
    <circle cx="50" cy="48" r="40.2"/>
    <path d="M50 15 79 65H21Z M50 17 77.3 64H22.7Z"/>
    <circle cx="50" cy="48" r="27" stroke-dasharray=".3 1.2"/>
    <circle class="ticks" cx="50" cy="48" r="19" stroke-dasharray=".43 1.23"/>
    {#if levels}<path class="ribbon" d="M47 29 C65 42 19 39 29 55 S60 38 69 42 Q78 48 53 67"/>{/if}
  </svg>
  {#each order as slot,i (slot)}
    {const p=$derived(pieces.find(item=>item.slot===slot))}
    {const xy=$derived(pair?(i?[21,76]:[79,20]):positions[slot])}
    {const level=$derived(p&&levels?.[p.id])}
    {const title=$derived(`${slots[slot]} · ${p?.name??'空槽'}${level!=null?` +${level}`:''}`)}
    <button data-slot={slot} class={{empty:!p,inner:!!levels&&(slot==='NECK'||slot==='OBJECT')}} style:left={`${xy[0]}%`} style:top={`${xy[1]}%`}
      aria-pressed={slot===selected} aria-label={title} {title} onclick={()=>select(slot)}>
      {#if p}<RelicIcon piece={p}/>{:else}空{/if}
      <span>{slots[slot]}{#if level!=null}<b>+{level}</b>{:else if !p}<b>—</b>{/if}</span>
    </button>
  {/each}
</div>
<style>
  .orbit{position:relative;container-type:inline-size;display:grid;place-items:center;margin:auto;width:min(100%,72dvh,680px);aspect-ratio:1;color:#ffe6ac}
  .rings{position:absolute;inset:0;width:100%;height:100%;fill:none;stroke:#afcaff7a;stroke-width:.27;pointer-events:none}
  .rings path,.rings circle+path+circle{stroke:#b3c8f32b}.ticks{stroke:#d7eaff;stroke-width:2.2;filter:drop-shadow(0 0 4px #89b5ff)}
  .rings .ribbon{stroke:#a4d5f780;stroke-width:1.3;stroke-linecap:round}
  button{position:absolute;transform:translate(-50%,-50%);width:18%;aspect-ratio:1;min-height:0;border-radius:50%;background:radial-gradient(ellipse at 50% 108%,#edbd6f,#634738 50%,#2a2233 85%);border:1px solid #ffe2a9;box-shadow:inset 0 0 0 3px #392939,0 0 0 .65cqw #14162e,0 0 0 .94cqw #ddbc83,0 0 1.9cqw #0d142d;color:#fff0ce}
  button:before{content:'';position:absolute;inset:-1.7cqw;border:1px solid transparent;border-top-color:#ffe0a4;border-radius:50%;rotate:-24deg}
  .inner{width:16.5%;background:#253354;box-shadow:0 0 0 .52cqw #172541,0 0 0 .8cqw #bae1ed,0 0 2cqw #9de3ff5c;border-color:#daeeff;color:#dcfaff}
  button.empty{background:#141e38e6;color:#a1b1ce;box-shadow:none;border:1px dashed #a0b2d18f}button.empty:before{display:none}
  .orbit:not(.dressed) button{min-width:44px}
  button span{display:flex;gap:.38em;align-items:baseline;position:absolute;top:calc(100% + 1.3cqw);white-space:nowrap;border-radius:2em;padding:0 .63em;font-size:clamp(11px,2.45cqw,16px);background:#0e1022f2;border:1px solid #cbb38880;color:#f0e8d9}
  button b{font-size:1.17em;font-weight:600}button.empty span{color:#b2c2dc;border-color:#bdc9e550}
  button[aria-pressed=true]{outline:.45cqw solid #ffefd0;outline-offset:1.25cqw;filter:drop-shadow(0 0 1.6cqw #ffda8c88)}
  button[aria-pressed=true] span{color:#231d2d;background:#ffe6ac;border-color:#fff0c9}
  button:focus-visible{outline:2px solid white;outline-offset:1.9cqw}
  @media(max-width:760px){.orbit{width:min(100%,36dvh,365px)}.dressed{width:min(100%,390px)}}
</style>
