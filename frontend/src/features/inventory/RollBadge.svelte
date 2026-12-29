<script lang="ts">
  let {hits}:{hits?:number}=$props()
</script>
{#if hits!=null}
  <span class={['rollBadge',{base:hits===0}]} role="img" aria-label={`强化命中 ${hits} 次`} title={`强化命中 ${hits} 次，不含首次获得`}>+{hits}</span>
{/if}
<style>
  .rollBadge{display:inline-block;flex:none;min-width:2em;padding:0 .32em;text-align:center;font:600 12px/1.45 'Segoe UI',sans-serif;letter-spacing:0;vertical-align:middle;border-radius:5px;color:#ffe1a1;background:#f2b9521c;box-shadow:inset 0 0 0 1px #eac78e50;text-shadow:none}
  .base{color:#b4c1d7;background:#adbfe810;box-shadow:inset 0 0 0 1px #adbfe830}
</style>
