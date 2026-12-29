<script lang="ts">
  import type {Profile} from '../../api/schema.ts'
  import Icon from '../../design/Icon.svelte'
  import {graph,lineage,type Trace} from './graph.ts'
  let {actor,trace=$bindable()}:{actor:Profile;trace:Trace}=$props()
  let map=$derived(graph(actor.traces))
  let path=$derived(lineage(actor.traces,trace))
  function glyph(t:Trace){
    const key=t.props[0]?.type??''
    if(key.startsWith('HP')) return 'heart'
    if(key.startsWith('Defence')) return 'guard'
    if(key.startsWith('Attack')) return 'basic'
    if(key.startsWith('Critical')) return 'target'
    if(key.startsWith('Speed')) return 'Wind'
    return ['basic','skill','bolt','logo','character'][t.point-1]??(t.point<=8?actor.element:'skill')
  }
</script>
<div class="graph" role="group" aria-label={`${actor.name}的行迹`}>
  <svg viewBox="0 0 100 100" aria-hidden="true">
    <circle cx="50" cy="41" r="11" stroke-dasharray=".25 1.2"/>
    {#each map.edges as {from,to} (to.id+from.id)}
      {const a=$derived(map.pos[from.point])}
      {const b=$derived(map.pos[to.point])}
      <line x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} data-from={from.id} data-to={to.id}
        class={{lit:path.has(to.id),next:from.id===trace.id}}/>
    {/each}
  </svg>
  <div class={['sigil',actor.element]}><Icon name={actor.element} size={46}/></div>
  {#each actor.traces as t (t.id)}
    {const minor=$derived(t.point>=9 && t.point<=18)}
    <button aria-label={`${t.kind} ${t.name} ${t.point}`} data-node={t.id} title={`${t.kind} ${t.name}`} aria-pressed={trace.id===t.id}
      class={{minor,ancestor:path.has(t.id),next:t.links.includes(trace.id),major:t.point>=6&&t.point<=8}}
      style:left={`${map.pos[t.point][0]}%`} style:top={`${map.pos[t.point][1]}%`} onclick={()=>trace=t}>
      <Icon name={glyph(t)}/>
      {#if t.point<=5}<span>{t.kind}</span>{/if}
    </button>
  {/each}
</div>
<style>
  .graph {position:relative;width:min(100%,71dvh,680px);aspect-ratio:1;margin:auto;container-type:inline-size;isolation:isolate}
  .graph>svg{position:absolute;inset:0;width:100%;height:100%;fill:none;stroke:#b0c9ed96;stroke-width:.5;pointer-events:none}
  circle{stroke:#deeaff5e;stroke-width:.32}line.lit{stroke:#ffdf98;stroke-width:.84}line.next{stroke:#89eced;stroke-width:.72}
  .sigil{position:absolute;left:50%;top:41%;transform:translate(-50%,-50%);opacity:.72}.sigil :global(svg){width:9cqw;height:9cqw}
  button{position:absolute;transform:translate(-50%,-50%);min-height:0;width:12.4%;aspect-ratio:1;border-radius:50%;background:radial-gradient(circle at 50% 90%,#4a618a,#1c233e 74%);border:1px solid #a1bcdf;outline:1px solid #b6c9ec66;outline-offset:2px;color:#f5f7ff}
  button:before{content:'';position:absolute;inset:-1.4cqw;border-radius:50%}
  button :global(svg){width:54%;height:54%}button.minor{width:8.6%;background:#273958;outline-offset:1px}
  button span{display:none}
  @container (min-width:480px){button:has(span){flex-direction:column;gap:0}button:has(span) :global(svg){height:44%;width:44%}button span{display:block;font-size:clamp(12px,2.25cqw,15px);line-height:1.3}}
  .major{background:radial-gradient(circle at 50% 90%,#745a48,#32293a);color:#ffdf98;border-color:#eac483}
  button.ancestor{border-color:#ffe0a6;color:#ffe0a6}button.next{border-color:#89eced;color:#89eced}
  button[aria-pressed=true]{background:#ffe7ad;color:#211e30;outline:2px solid #f1d59c;box-shadow:0 0 22px #e4bc7666}
  button:focus-visible{outline:2px solid white;outline-offset:4px}
  @media(max-width:760px){.graph{width:min(100%,390px)}}
</style>
