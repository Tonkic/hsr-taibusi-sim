<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  let {title,close,children,compact=false}:{title:string;close:()=>void;children:Snippet;compact?:boolean} = $props()
  let dialog:HTMLDialogElement
  onMount(() => {
    const trigger = document.activeElement
    dialog.showModal()
    return () => {
      dialog.close()
      if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus({preventScroll:true})
    }
  })
</script>
<dialog bind:this={dialog} class={{compact}} aria-label={title} oncancel={e=>{e.preventDefault();close()}}
  onclick={e=>{if(e.target===dialog)close()}}>
  <div class="sheet">
    <header><h2>{title}</h2><button class="icon" aria-label="关闭" onclick={close}><Icon name="close"/></button></header>
    <div class="content">{@render children()}</div>
  </div>
</dialog>
