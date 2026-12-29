<script lang="ts">
  import {getContext,onDestroy} from 'svelte'
  import type {Build} from '../../api/schema.ts'
  const classic=getContext<(gear:Build)=>void>('classic')
  let preview=$state.raw<Build>()
  import TierSearch from './TierSearch.svelte'
  import GuideTeam from './GuideTeam.svelte'
  import {guards, type Value,type Archive,type GuideBook,type Panel} from '../../api/schema.ts'
  import {ApiError,type ApiClient} from '../../api/client.ts'
  import {Requests,type Session} from '../../app/session.ts'
  import {checkpoint,rosterName,type Adopt,type Position} from '../axis/planning.ts'
  import {number} from '../battle/display.ts'
  import {slots,label} from '../dossier/labels.ts'
  import RelicIcon from '../dossier/RelicIcon.svelte'
  import {details} from './fitting.ts'
  import {optionName} from './tuning.ts'
  import {scores,optimized,allocated,allocation,inBattle,inventoryConfig,optimizedCopy,type Outfit,type Stock} from './stock.ts'
  let {stock,data,session,api,adopt}:{stock:Stock;data?:Archive;session:Session;api:ApiClient;adopt:Adopt}=$props()
  const {shape,list,text,num,bool,maybe}=guards
  const retention=shape({digest:text,release:text,pieces:list(shape({index:num,covered:bool,mainMatch:maybe(bool),profiles:maybe(list(num))}))})
  let tab=$state('遗器评分'),busy=$state(false),error=$state(''),query=$state(''),slot=$state(''),sort=$state('原序号')
  let deployed=$derived(session.config.teams.flat().map(p=>p.id)),all=$derived(Object.keys(session.options.roster))
  let id=$derived(deployed.find(x=>stock.characters[x])??Object.keys(stock.characters).find(x=>all.includes(x))??deployed[0])
  let name=$derived(rosterName(session,id)),actor=$derived(stock.characters[id]??inBattle(session)[id]??{id,training:'max' as const,level:80,cone:null,eidolon:0,relics:[]})
  let borrow=$state(false),unknown=$state(false),speed=$state(0),crit=$state(0),width=$state(10),top=$state(12),runs=$state(1),objective=$state('score')
  let weights=$state<Record<string,number>>({}),sets=$state<Record<string,number>>({}),mains=$state<Record<string,string>>({})
  let ranking=$state.raw<Value<typeof scores>>(),results=$state.raw<Value<typeof optimized>>(),looks=$state.raw<Value<typeof allocated>>()
  let keep=$state.raw<Value<typeof retention>>(),guide=$state.raw<GuideBook>(),build=$state(-1),branch=$state(0),combo=$state(0)
  let profile=$derived(guide?.profiles.find(x=>x.ids.includes(id))),guidance=$derived(profile?.builds[build])
  let plan=$state.raw<Position>(),panel=$state.raw<Panel>(),note=$state(''),cap=$derived(Math.max(8,session.run.result.gold)),count=$derived(session.config.countBy??'item')
  let scenario=$state(''),selectedCone=$state(-1)
  let includeCones=$state(false)
  let pieces=$derived.by(()=>{void id;return Object.fromEntries(Object.keys(slots).map(k=>[k,-1]))})
  let lookup=$derived(new Map(data?.sets.flatMap(set=>set.pieces.map(piece=>[piece.id,{piece,set}] as const))))
  const slotOf=(r:Build['relics'][number])=>lookup.get(r.id)?.piece.slot
  const owner=(v:{owner?:string|null;unidentified_owner?:boolean|null;conflict?:boolean|null;locked?:boolean|null})=>[v.conflict?'冲突':'',v.unidentified_owner?'归属未知':v.owner?rosterName(session,v.owner):'未穿戴',v.locked?'锁定':''].filter(Boolean).join(' · ')
  let rows=$derived(stock.relics.map((r,i)=>({r,i,ref:lookup.get(r.item.id),p:ranking?.pieces[i]})).filter(({r,ref,i})=>(!slot||(ref?.piece.slot??r.slot)===slot)&&[i+1,r.item.id,ref?.piece.name,ref?.set.name,owner(r)].join(' ').includes(query.trim())).sort((a,b)=>sort==='评分'?(b.p?.score??0)-(a.p?.score??0):sort==='强化收益'?(b.p?.next_gain??0)-(a.p?.next_gain??0):a.i-b.i))
  let setsInStock=$derived([...new Set(stock.relics.map(r=>lookup.get(r.item.id)?.set).filter(Boolean))])
  const gate=new Requests()
  function cancel(){gate.cancel('stock');busy=false}
  onDestroy(cancel)
  function reset(){cancel();error='';panel=undefined;plan=undefined;looks=undefined;results=undefined;ranking=undefined;keep=undefined;note=''}
  function work<T>(read:(signal:AbortSignal)=>Promise<T>,done:(value:T)=>void){
    busy=true;error='';note='';plan=undefined;panel=undefined
    gate.latest('stock',read,done,m=>error=m,()=>busy=false)
  }
  function book(){work(signal=>api.guides(stock.release,signal),v=>guide=v)}
  const meta=()=>({release:stock.release,digest:guide?.digest,id,eidolon:actor.eidolon,build,branch})
  function rate(){
    const items=stock.relics.map(r=>r.item)
    work(async signal=>{
      const r=guidance?(await api.tool('/guides/apply',{action:'score',...meta(),items},shape({scoring:scores}),signal)).scoring:
        await api.tool('/score',{id,items,weights:Object.keys(weights).length?weights:undefined},scores,signal)
      if(r.pieces.length!==items.length)throw new ApiError('评分条目与库存数量不一致')
      return r
    },v=>{ranking=v;sort='评分'})
  }
  function retain(){work(async signal=>{
    const g=await api.guides(stock.release,signal)
    const r=await api.tool('/guides/apply',{action:'retain',release:g.release,digest:g.digest,items:stock.relics.map(r=>r.item)},retention,signal)
    if(r.release!==g.release||r.digest!==g.digest)throw new ApiError('攻略已变化')
    return {r,g}
  },v=>{guide=v.g;keep=v.r})}
  function optimize(){
    results=undefined
    work(async signal=>{
      let scene:unknown
      if(objective!=='score')try{scene=JSON.parse(scenario)}catch{throw new ApiError('请提供包含该角色的单靶场景 JSON')}
      const indexes=(rows:Stock['relics']|Stock['cones'])=>rows.flatMap((r,i)=>r.conflict||r.unidentified_owner?[]:[i])
      const items=indexes(stock.relics),cones=indexes(stock.cones)
      const input={build:actor,items:items.map(i=>stock.relics[i]),cones:includeCones?cones.map(i=>stock.cones[i]):undefined,borrow,objective,speed,crit,width,top,runs,scenario:scene,mains:Object.fromEntries(Object.entries(mains).filter(([,v])=>v))}
      const value=guidance?(await api.tool('/guides/apply',{action:'optimize',...meta(),combination:combo,input},shape({optimization:optimized}),signal)).optimization:
        await api.tool('/optimize',{...input,sets:Object.fromEntries(Object.entries(sets).filter(([,n])=>n)),weights:Object.keys(weights).length?weights:undefined},optimized,signal)
      for(const row of value.results){
        row.indexes=row.indexes.map(i=>items[i]??-1)
        if(row.cone_index!=null)row.cone_index=cones[row.cone_index]??-1
      }
      return value
    },v=>results=v)
  }
  function distribute(){
    looks=undefined
    work(async signal=>{
      const worn=inBattle(session)
      for(const key of deployed)if(stock.characters[key])worn[key]=stock.characters[key]
      const config=inventoryConfig(session,worn)
      return api.tool('/lab/allocate',{...config,cap,countBy:count,items:stock.relics,cones:stock.cones,borrow,unknown},allocated,signal)
    },v=>looks=v)
  }
  function useLook(look:Outfit){
    try{plan=allocation(session,stock,look,borrow,unknown);plan.config.countBy=count;plan.config.cap=cap;note=`全队分配 · ${look.style} · ${look.gold} 金`;error=''}catch(e){error=String(e)}
  }
  function tryOn(indexes?:number[],coneIndex?:number|null){
    work(async signal=>{
      const worn=inBattle(session),entry=stock.cones[indexes?coneIndex??-1:selectedCone]
      if((coneIndex!=null&&!entry)||entry&&(entry.conflict||entry.unidentified_owner||(!borrow&&entry.owner&&entry.owner!==id)))throw new ApiError('该光锥归属不符，请核对借用设置')
      const relics=indexes?optimizedCopy(stock,id,indexes,borrow):actor.relics.filter(r=>pieces[slotOf(r)??'']===-1||!slotOf(r))
      if(!indexes)for(const index of Object.values(pieces)){
        const r=stock.relics[index]
        if(!r)continue
        if(r.conflict||r.unidentified_owner||(!borrow&&r.owner&&r.owner!==id))throw new ApiError('遗器归属与借用设置不一致')
        relics.push(r.item)
      }
      const next={...actor,cone:!indexes&&selectedCone===-2?null:entry?.item??actor.cone,relics}
      const stats=await api.panel(next,signal)
      return {next,stats,candidate:worn[id]?checkpoint(inventoryConfig(session,{...worn,[id]:next}),session.node):undefined}
    },v=>{preview=v.next;panel=v.stats;plan=v.candidate;note=`${name} · 单人模拟副本（不占用实物）`})
  }
</script>
<div class="lab stockActions">
  <div class="pair">{#each ['遗器评分','手动试装','自动配装','跨队分配'] as key}<button aria-pressed={tab===key} onclick={()=>{reset();tab=key;query='';selectedCone=-1}}>{key}</button>{/each}</div>
  {#if plan||panel}
    <section class="brief verdict"><strong>{note}</strong>
      {#if panel}<p>生命值 {number(panel.hp)} · 攻击力 {number(panel.atk)}<br/>速度 {number(panel.spd)} · 暴击率 {number(panel.crit_rate*100)}%</p>{#each panel.warnings as msg}<small>{msg}</small>{/each}{/if}
      {#if panel&&preview}<button onclick={()=>preview&&classic(preview)}>带入单靶演练</button>{/if}
      {#if plan}<small>确认后替换模拟装备并清空行动轴。原文件和背包不变。</small><button class="primary" onclick={()=>plan&&adopt(plan)}>确认配装并开局</button>
      {:else}<small>该角色不在本场阵容，可先在手动编队中换入。</small>{/if}
      <button onclick={()=>{panel=undefined;plan=undefined}}>返回候选</button>
    </section>
  {:else}
    <fieldset disabled={busy}>
      {#if tab!=='跨队分配'}
        <label>目标角色<select value={id} onchange={e=>{id=e.currentTarget.value;reset();build=-1;branch=0;combo=0;weights={};selectedCone=-1}}>{#each all as key}<option value={key}>{rosterName(session,key)} · {key}{deployed.includes(key)?' · 出战':''}</option>{/each}</select></label>
        <small>{stock.characters[id]?'导入记录':deployed.includes(id)?'本场配装':'空装'} · 满练度模拟 · 星魂 {actor.eidolon}</small>
      {/if}
      {#if tab!=='遗器评分'}<label><input type="checkbox" bind:checked={borrow} onchange={reset}/>允许借用其他角色装备</label>{/if}
      {#if tab==='遗器评分'||tab==='自动配装'}
        <details><summary>评分权重与离线攻略</summary>
          {#if !guide}<button onclick={book}>读取攻略方案</button>{:else}
            <label>养成方案<select bind:value={build} onchange={()=>{reset();branch=0;combo=0}}><option value={-1}>常规权重</option>{#each profile?.builds??[] as b,i}<option value={i}>{b.name}</option>{/each}</select></label>
            {#if guidance}<label>搭配分支<select bind:value={branch} onchange={()=>{reset();combo=0}}>{#each guidance.gear as _,i}<option value={i}>方案 {i+1}</option>{/each}</select></label>
              {#if tab==='自动配装'}<label>组合序号<input type="number" min="0" step="1" bind:value={combo} oninput={reset}/></label><small>对应攻略中的遗器组合，从 0 开始。</small>{/if}
            {/if}
          {/if}
          {#if !guidance}
            {#each data?.subAffixes['5']??[] as a}<label>{optionName(a.property)}<input type="number" min="0" max="2" step="0.01" placeholder={String(ranking?.weights[a.property]??'默认')} value={weights[a.property]} oninput={e=>{const v=e.currentTarget.value;if(v)weights[a.property]=+v;else delete weights[a.property];reset()}}/></label>{/each}
            <button onclick={()=>{weights={};reset()}}>还原默认权重</button>
          {/if}
        </details>
      {/if}
      {#if tab==='遗器评分'}
        <div class="pair"><button class="primary" onclick={rate}>计算评分</button><button onclick={retain}>攻略留存建议</button></div>
        {#if ranking}<small>评分依据：{ranking.source} · {ranking.pieces.length} 件</small>{/if}
        <input type="search" bind:value={query} aria-label="查找库存遗器" placeholder="名称 / 套装 / 穿戴人 / 编号"/>
        <div class="pair"><select aria-label="遗器部位" bind:value={slot}><option value="">全部部位</option>{#each Object.entries(slots) as [key,title]}<option value={key}>{title}</option>{/each}</select><select aria-label="库存排序" bind:value={sort}><option>原序号</option><option>评分</option><option>强化收益</option></select></div>
        <small>共 {rows.length} 件 · 编号按原数组从 1 显示。留存和强化收益仅为建议。</small>
        <div class="stockList">{#each rows as {i,r,ref,p} (i)}
          <details><summary><span class="row">{#if ref}<RelicIcon piece={ref.piece} size={40}/>{/if}<span>#{i+1} {ref?.piece.name??r.item.id} +{r.item.level}<br/><small>{owner(r)}</small></span>{#if p}<strong>{number(p.score)} 分</strong>{/if}</span></summary>
            {#if data&&ref}{#each details(data,{...ref,key:String(i),item:r.item}) as a}<div>{label(a.property)}　{a.text}</div>{/each}{/if}
            {#if p}<p>主属性 {number(p.main_score)} · 副属性 {number(p.sub_score)} · 有效 {number(p.useful)}<br/>{p.capped?'已满级':`升至 +${p.next_level} 预计 +${number(p.next_gain)} 分`}</p>{/if}
            {#if keep}{const tip=$derived(keep.pieces.find(t=>t.index===i))}<small>{!tip?.covered?'攻略未覆盖':tip.mainMatch?'主属性匹配':'主属性未匹配'}　{tip?.profiles?.map(n=>guide?.profiles[n]?.name).join('、')??''}</small>{/if}
          </details>
        {/each}</div>
      {:else if tab==='手动试装'}
        <label>模拟光锥<select bind:value={selectedCone}><option value={-1}>原穿戴</option><option value={-2}>卸下</option>{#each stock.cones as c,i}<option value={i}>#{i+1} {data?.cones.find(x=>x.id===c.item.id)?.name??c.item.id} · Lv.{c.item.level} 叠{c.item.rank} · {owner(c)}</option>{/each}</select></label>
        {#if data}{#each Object.entries(slots) as [key,title]}
          <label>{title}<select aria-label={title} bind:value={pieces[key]}><option value={-1}>原穿戴</option><option value={-2}>卸下</option>{#each stock.relics as r,i}{#if slotOf(r.item)===key}<option value={i}>#{i+1} {lookup.get(r.item.id)?.piece.name} +{r.item.level} · {owner(r)}</option>{/if}{/each}</select></label>
        {/each}{/if}
        <button class="primary" onclick={()=>tryOn()}>预览穿戴面板</button>
      {:else if tab==='自动配装'}
        <form onsubmit={e=>{e.preventDefault();optimize()}} oninput={()=>results=undefined}>
          <label><input type="checkbox" bind:checked={includeCones}/>同时优化库存光锥</label>
          <label>优化目标<select bind:value={objective}><option value="score">遗器评分</option><option value="damage">单靶伤害</option><option value="heal">单靶治疗</option></select></label>
          {#if objective!=='score'}<small>仅适用于单靶引擎支持的角色及目标，填入场景而非交互回放。</small><textarea aria-label="优化场景 JSON" bind:value={scenario}></textarea>{/if}
          <label>最低速度<input required type="number" min="0" max="1000" step="any" bind:value={speed}/></label>
          <label>暴击率 %<input required type="number" min="0" max="100" step="any" bind:value={crit}/></label>
          <details><summary>套装、主词条与搜索参数</summary>
            {#if !guidance}{#each setsInStock as set}{#if set}<label>{set.name}<select bind:value={sets[set.id]}><option value={0}>不限</option><option value={2}>2 件</option>{#if set.kind==='cavern'}<option value={4}>4 件</option>{/if}</select></label>{/if}{/each}{/if}
            {#each ['BODY','FOOT','NECK','OBJECT'] as key,i}<label>{slots[key]}<select bind:value={mains[key]}><option value="">不限</option>{#each data?.mainAffixes[String(53+i)]??[] as a}<option value={a.property}>{optionName(a.property)}</option>{/each}</select></label>{/each}
            <label>候选宽度<input type="number" min="6" max="18" required bind:value={width}/></label><label>复评数<input type="number" min="1" max="64" required bind:value={top}/></label><label>复评次数<input type="number" min="1" max="32" required bind:value={runs}/></label>
          </details>
          <button class="primary">搜索配装</button>
        </form>
      {:else}
        <small>按当前全部出战位置分配，每件光锥和遗器只能使用一次。库存有对应角色时使用其星魂，缺失时沿用本场。</small>
        <label><input type="checkbox" bind:checked={unknown} onchange={reset}/>允许使用归属未知的装备</label>
        <label>金数口径<select bind:value={count} onchange={reset}><option value="item">按件</option><option value="copy">按副本</option></select></label>
        <label>金数上限<input type="number" min="0" max={session.config.teams.length===3?144:96} bind:value={cap} oninput={reset}/></label>
        <details><summary>攻略整队分配</summary>
          {#if !guide}<button onclick={book}>读取攻略方案</button>{:else}<GuideTeam {api} {session} {stock} {guide} {adopt} {borrow} {unknown} {count}/>{/if}
        </details>
        <button class="primary" onclick={distribute}>计算跨队分配</button>
      {/if}
    </fieldset>
    {#if busy}<button onclick={cancel}>取消计算</button>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if results}<small>已检查 {results.search.checked} / {results.search.total} 组 · {results.search.trimmed?'已预选候选':'未裁剪'}</small>
      {#each results.results as r}<div class="brief"><strong>{number(r.score)} · 速度 {number(r.speed)} · 暴击率 {number(r.crit*100)}%</strong>
        <small>{Object.entries(r.sets).map(([id,n])=>`${data?.sets.find(s=>s.id===id)?.name??id} ×${n}`).join(' · ')}</small>
        <small>遗器 #{r.indexes.map(n=>n+1).join(' / #')} · {r.valid===false?'未满足门槛':'候选'}{r.lift!=null?` · 变化 ${number(r.lift)}`:''}</small>
        {#if r.cone_index!=null}<small>光锥 #{r.cone_index+1}</small>{/if}
        <button onclick={()=>tryOn(r.indexes,r.cone_index)}>试穿此方案</button></div>{:else}<p>没有匹配的六件套组合，请核对归属和门槛。</p>{/each}
    {/if}
    {#if looks}<TierSearch {api} {session} {stock} {looks} {borrow} {unknown} {cap} {count} {adopt}/>{#each looks.variants as variant,i}
      <details open={i===looks.best}><summary>{i===looks.best?'推荐 · ':''}{variant.gold} 金 · {variant.style} · {number(variant.score)} 分</summary>
        {#each [variant,...variant.alternatives] as look}<div class="brief">
          <b>{look.style} · {look.gold} 金</b>
          {#each look.members as m}<div>{rosterName(session,m.id)} · {m.name} #{m.cone+1} {m.unknown?'归属未知':''}<br/><small>速度 {m.speed} · 回能 {m.regen}% · {m.sets.join(' / ')}<br/>遗器 #{m.relics.map(n=>n+1).join(' / #')}</small></div>{/each}
          <button onclick={()=>useLook(look)}>核对并预览分配</button>
        </div>{/each}
      </details>
    {/each}{/if}
  {/if}
</div>
<style>
  .stockList{max-height:44dvh;overflow:auto;overscroll-behavior:contain;scrollbar-width:thin}.stockList details{content-visibility:auto;contain-intrinsic-size:auto 66px}.stockList summary{list-style:none}.stockList strong{margin-left:auto;flex:none}.stockList .row{font-size:14px}.stockList div{font-size:13px;color:var(--sub)}details label{margin:5px 0}
</style>
