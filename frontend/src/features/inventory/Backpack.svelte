<script lang="ts">
  import {onDestroy} from 'svelte'
  import type {Value,Archive} from '../../api/schema.ts'
  import {ApiError,type ApiClient} from '../../api/client.ts'
  import {Requests,type Session} from '../../app/session.ts'
  import {rosterName,type Adopt} from '../axis/planning.ts'
  import {mergeStock,inventory,preview,files,sampleStock,type Stock} from './stock.ts'
  import StockActions from './StockActions.svelte'
  import {guards} from '../../api/schema.ts'
  let {session,api,stock=$bindable(),adopt,lineup,planner}:{session:Session;api:ApiClient;stock?:Stock;adopt:Adopt;lineup:()=>void;planner:()=>void}=$props()
  let file=$state.raw<File>(),staged=$state.raw<Stock>(),entries=$state.raw<Value<typeof files>>()
  let busy=$state(false),error=$state(''),data=$state.raw<Archive>(),warning=$state('')
  const gate=new Requests()
  let release=$derived(session.config.pin.split(':')[1])
  let expanded=$derived(!stock)
  function cancel(){gate.cancel('read');busy=false}
  onDestroy(()=>{cancel();gate.cancel('art')})
  $effect(()=>{
    if(stock)gate.latest('art',signal=>api.dossier(session.config.pin,signal),v=>data=v,m=>warning=m,()=>{})
  })
  function read(kind:'file'|'list'|'key',key?:string){
    busy=true;error='';staged=undefined
    gate.latest('read',async signal=>{
      const {active}=await api.tool('/data/status',{},guards.shape({active:guards.text}),signal)
      if(active!=='builtin'&&active!==release)throw new ApiError('战场和库存数据版本不一致，请重新开局')
      if(kind==='list')return api.tool('/data/stock-list',{},files,signal)
      let raw:Value<typeof inventory>
      if(kind==='key'){
        const response=await api.tool('/data/stock-preview',{active,key},preview,signal)
        if(response.version!==active)throw new ApiError('本机导出已变化，请重新选择')
        raw=response.stock
      }else{
        let body:unknown
        try{body=JSON.parse((await file!.text()).replace(/^\uFEFF/,''))}catch{throw new ApiError('不能读取库存 JSON')}
        if(!guards.record(body))throw new ApiError('库存必须是 JSON 对象')
        raw=await api.tool('/inventory',body,inventory,signal)
      }
      return mergeStock(raw,release,stock)
    },v=>{if('files' in v)entries=v;else staged=v},m=>error=m,()=>busy=false)
  }
</script>
{#snippet info(value:Stock)}
  <b>{value.source} · {Object.keys(value.characters).length} 名角色</b>
  <small>光锥 {value.cones.length} · 遗器 {value.relics.length} · 异常 {value.issue_count}</small>
  {#if value.issue_count}<details><summary>查看导入提示</summary>{#each value.issues as msg}<p>{msg}</p>{/each}</details>{/if}
{/snippet}
<div class="lab backpack">
  <small>仅在本机处理，库存保留在当前页面内存中。关闭背包不清空；刷新页面后需重新导入。不会写回原文件。</small>
  <details bind:open={expanded}>
    <summary>{stock?'更换库存或使用本场副本':'选择库存来源'}</summary>
    <fieldset disabled={busy}>
      <input aria-label="选择库存 JSON" type="file" accept=".json,application/json" onchange={e=>{file=e.currentTarget.files?.[0];staged=undefined}}/>
      <div class="pair"><button disabled={!file} onclick={()=>read('file')}>预览库存</button><button onclick={()=>read('list')}>查找本机导出</button></div>
      {#if entries}{#each entries.files as f}<button onclick={()=>read('key',f.key)}>{f.source} · {f.date} · {Math.ceil(f.bytes/1024)} KiB</button>{:else}<small>没有可用的本机导出。</small>{/each}{/if}
      <button onclick={()=>{try{staged=sampleStock(session);error=''}catch(e){error=String(e)}}}>使用本场装备副本</button>
    </fieldset>
  </details>
  {#if busy}<button onclick={cancel}>取消读取</button>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if staged}
    <section class="brief verdict">{@render info(staged)}
      {#if staged.baseSource}<strong>仅替换光锥，保留原角色和遗器，清除旧光锥穿戴关系。</strong>{/if}
      <small>{Object.keys(staged.characters).map(id=>rosterName(session,id)).join(' · ')}</small>
      <small>只替换本页背包，不改变当前战斗。模拟副本不能作为真实持有证明。</small>
      <div class="pair"><button onclick={()=>staged=undefined}>取消</button><button class="primary" onclick={()=>{stock=staged;staged=undefined;entries=undefined}}>确认使用</button></div>
    </section>
  {:else if stock}
    <section class="brief">{@render info(stock)}
      <div class="pair"><button onclick={lineup}>手动编队</button><button onclick={planner}>自动配队</button></div>
      <small>编队与自动配队可在装备来源中选择导入库存。使用原穿戴的模拟副本，实战按满练度计算。</small>
    </section>
    {#if warning}<small>{warning}，使用模板 ID 显示。</small>{/if}
    {#key stock}<StockActions {stock} {data} {session} {api} {adopt}/>{/key}
    <button onclick={()=>{stock=undefined;entries=undefined;file=undefined}}>清空背包（保留本场配装）</button>
  {/if}
</div>
