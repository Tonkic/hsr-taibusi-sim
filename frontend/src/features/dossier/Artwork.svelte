<script lang="ts">
  import Icon from '../../design/Icon.svelte'
  import {image} from './labels.ts'
  let {hash,name,card=false}:{hash?:string|null;name:string;card?:boolean}=$props()
  let failed=$state<string>()
  let enlarged=$state(false)
  let viewer=$state<HTMLDialogElement>()
  let src=$derived(image(hash))
</script>
{#if src && src!==failed}
  <button class={['artwork',{card}]} aria-label={`放大${name}${card?'卡面':'立绘'}`} onclick={()=>{enlarged=false;viewer?.showModal()}}>
    <img {src} alt={name} draggable="false" onerror={e=>failed=e.currentTarget.getAttribute('src')??''}/>
    <span><Icon name="full" size={18}/></span>
  </button>
  <dialog class="viewer" bind:this={viewer} aria-label={name}>
    <button class="exit" aria-label="关闭大图" onclick={()=>viewer?.close()}><Icon name="close"/></button>
    <button class={['picture',{enlarged}]} aria-label="切换缩放" aria-pressed={enlarged} onclick={()=>enlarged=!enlarged}><img {src} alt={name}/></button>
  </dialog>
{:else}
  <div class="noArt"><b>{name}</b><small>本机暂无图片</small></div>
{/if}
<style>
  .artwork,.noArt {position:relative;width:100%;height:100%;display:grid;place-items:center;min-width:0;cursor:zoom-in}
  .artwork img {position:absolute;width:120%;max-width:none;height:113%;object-fit:contain;filter:drop-shadow(0 14px 12px #060c2366);pointer-events:none}
  .artwork.card img {width:94%;height:87%;transform:rotate(-8deg);filter:drop-shadow(6px 16px 15px #02071888)}
  .artwork span,.exit {display:grid;place-items:center;position:absolute;bottom:6%;right:8%;border:1px solid #d7e2f675;background:#192139b0;border-radius:50%;width:42px;height:42px}
  .noArt {cursor:default;align-content:center;gap:8px}.noArt b{font-size:24px}
  dialog.viewer {inset:0;width:100%;height:100dvh;max-height:none;border:none;border-radius:0;background:#030918ed;overscroll-behavior:contain}
  .picture {width:100%;height:100%;cursor:zoom-in}.picture.enlarged {width:180%;height:180%;cursor:zoom-out}
  .picture img{width:100%;height:100%;object-fit:contain}.exit{position:fixed;right:18px;top:18px;z-index:1}
  @media(max-width:760px){.artwork img{width:100%;height:106%}.artwork span{right:4%;bottom:4%;width:34px;height:34px}}
</style>
