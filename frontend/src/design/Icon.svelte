<script lang="ts">
  let {name, size=20}:{name:string;size?:number} = $props()
</script>
<svg width={size} height={size} viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" fill="none" aria-hidden="true">
  <use href={`#icon-${name}`}/>
</svg>
