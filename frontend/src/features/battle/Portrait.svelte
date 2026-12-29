<script lang="ts">
  let {src,name,large=false,lazy=false}:{src?:string;name:string;large?:boolean;lazy?:boolean}=$props()
  let failed=$state<string>()
</script>
<span class={['portrait',{piece:large}]} aria-hidden="true">
  {#if src && src!==failed}
    {#key src}
      <img {src} loading={lazy?'lazy':'eager'} alt="" draggable="false" onerror={()=>failed=src}/>
    {/key}
  {:else}
    <span class="missing">{large?name:name.slice(0,1)}</span>
  {/if}
</span>
