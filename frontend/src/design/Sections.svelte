<script lang="ts" module>
  export type Section='battle'|'card'|'cones'|'relics'
  const links=[['battle','战斗','basic'],['card','角色','character'],['cones','光锥','cone'],['relics','遗器','relic']] as const
</script>
<script lang="ts">
  import Icon from './Icon.svelte'
  let {current,go}:{current:Section;go:(section:Section)=>void}=$props()
</script>
<div class="sections" role="group" aria-label="页面导航">
  {#each links as [page,title,icon]}
    <button aria-current={current===page?'page':undefined} onclick={()=>go(page)}><Icon name={icon}/>{title}</button>
  {/each}
</div>
<style>
  .sections {display:flex;align-self:stretch;gap:clamp(5px,1vw,18px)}
  button {position:relative;color:#bcc9dd;letter-spacing:2px;padding:0 clamp(8px,1.2vw,24px);white-space:nowrap;font-weight:600;font-size:16px;border-radius:0}
  button[aria-current] {color:#ffe2a1;background:linear-gradient(0deg,#fdd37e1f,transparent)}
  button[aria-current]::before {content:'';position:absolute;inset:auto 0 0;height:2px;background:linear-gradient(90deg,transparent,#ffdd98 25% 75%,transparent)}
  button[aria-current]::after {content:'';position:absolute;bottom:-2px;width:7px;height:7px;background:#ffe8b4;transform:rotate(45deg)}
  @media(max-width:1050px){button{font-size:14px;padding:0 7px;gap:5px;letter-spacing:1px}}
  @media(max-width:740px){.sections{flex:1;gap:0}button{flex:1;font-size:13px;letter-spacing:0;padding:0 4px;gap:1px;flex-direction:column}button :global(svg){width:17px;height:17px}}
</style>
