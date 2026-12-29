<script lang="ts">
  import { onMount, setContext } from 'svelte'
  import type { Book } from '../features/inventory/fitting.ts'
  import type { ApiClient } from '../api/client.ts'
  import {replay,type Config,type RunBody,type Model} from '../api/schema.ts'
  import {ApiError} from '../api/client.ts'
  import type { Images } from '../media/index.ts'
  import { Requests, checked, append, type Session } from './session.ts'
  import Icon from '../design/Icon.svelte'
  import Sheet from '../design/Sheet.svelte'
  import Board from '../features/battle/Board.svelte'
  import StageSetup from '../features/battle/StageSetup.svelte'
  import Portrait from '../features/battle/Portrait.svelte'
  import Inspect from '../features/axis/Inspect.svelte'
  import { number } from '../features/battle/display.ts'
  import Sections from '../design/Sections.svelte'
  import Archive from '../features/dossier/Archive.svelte'
  import '../design/lab.css'
  import {checkpoint,position,sides,type Position} from '../features/axis/planning.ts'
  import Planner from '../features/axis/Planner.svelte'
  import Lineup from '../features/battle/Lineup.svelte'
  import type {Stock} from '../features/inventory/stock.ts'
  let stock=$state.raw<Stock>()
  let history=$state.raw<Position[]>([])
  let session = $state.raw<Session>()
  let tape=$state.raw<Session>(),viewer=$state(false),playing=$state(false),speed=$state(1),seeking=$state(false)
  let full=$derived(tape&&session?{...tape,node:session.node}:session)
  function pause(){playing=false;requests.cancel('seek');seeking=false}
  let trial=$state.raw<import('../api/schema.ts').Build>()
  setContext('classic',(v:typeof trial)=>{trial=v;show('tools')})
  function seek(step:number,auto=false){
    const base=session,all=full
    if(!base||!all||busy||api.demo)return
    pause();stack=[];viewer=true;seeking=true
    const {config,node,options}=base
    const lines=base.lines.map((l,i)=>i===node?all.lines[i].slice(0,Math.max(0,step)):l)
    playing=auto
    requests.latest('seek',async signal=>step===Infinity?all:{...checked(options,config,await api.run({...config,lines},signal),lines),node},
      v=>{tape=all;session=v;playing=auto&&lines[node].length<all.lines[node].length},
      reason=>{playing=false;problem=reason},()=>seeking=false)
  }
  function toggle(){
    if(playing)return pause()
    if(!session||!full)return
    const n=session.node,step=session.lines[n].length
    if(full.lines[n].length)seek(step<full.lines[n].length?step+1:0,true)
  }
  $effect(()=>{
    if(playing&&!seeking&&session){
      const next=session.lines[session.node].length+1
      const timer=setTimeout(()=>seek(next,true),850/speed)
      return ()=>clearTimeout(timer)
    }
  })

  let {api}:{api:ApiClient} = $props()
  const fittings=$state<Book>({drafts:{},filters:{},settings:{}})
  setContext('relicBook',fittings)
  let images=$state.raw<Images>({party:new Map(),enemy:new Map()})
  let busy = $state(false)
  let problem = $state('')
  let model=$state<Model>(4)
  const requests = new Requests()
  const titles = {team:'队伍与编队',axis:'行动检查',help:'操作说明',demo:'模拟接口',reset:'重新开局',card:'角色',cones:'光锥',relics:'遗器',stage:'关卡详情',planner:'AI 搜轴',lineup:'手动编队',stock:'背包与配装',tools:'更多工具'}
  type Page = keyof typeof titles
  let stack = $state<Page[]>([])
  let card = $state(0)
  let panel = $derived(stack.at(-1))
  function show(page:Page, slot=0) {
    if (busy) return
    pause()
    if (page==='card'||page==='cones'||page==='relics') card=slot
    stack.push(page)
  }
  function close() { stack.pop() }
  $effect(()=>{if(!stack.includes('tools'))trial=undefined})
  function load(key:'load'|'step'|'probe'|'apply', read:(signal:AbortSignal)=>Promise<Session|undefined>,applied:string[]=[],undo=false,complete?:()=>Session|undefined) {
    if (busy) return
    pause();busy=true; problem=''; stack=[]
    requests.latest(key,read,value=>{
      if(!value)return
      if(key==='load'){
        fittings.drafts={};fittings.settings={};history=[]
        if(stock?.release!==value.config.pin.split(':')[1])stock=undefined
        model=value.config.pin[0]==='4'?4:value.config.pin[0]==='3'?3:2
      }
      if(key==='apply'&&session)history=undo?history.slice(0,-1):[...history,{...position(session),tape}]
      tape=complete?.();viewer=!!tape
      for(const id of applied){delete fittings.drafts[id];delete fittings.settings[id]}
      session=value
    },reason=>problem=reason,()=>busy=false)
  }
  function open() {
    load('load',async signal=>{
      const options=await api.options(signal,api.demo?2:model)
      const config=api.defaults(options)
      return checked(options,config,await api.run(config,signal))
    })
  }
  function restore(file:File){
    load('load',async signal=>{
      let json:unknown
      try{json=JSON.parse((await file.text()).replace(/^\uFEFF/,''))}catch{throw new ApiError('无法读取回放 JSON')}
      if(!replay(json)||json.format!=='star-lab-1')throw new ApiError('请选择包含关卡、队伍和行动轴的 star-lab-1 回放')
      const {lines,...config}=json.request
      const version=config.pin[0]
      const options=await api.options(signal,version==='4'?4:version==='3'?3:2)
      if(config.pin!==(version==='1'?options.legacyPin:options.pin))throw new ApiError('回放与当前数据版本不符，未替换战场')
      return checked(options,config,await api.run({...config,lines},signal),lines)
    })
  }
  function adopt({config,lines,node,tape:original}:Position,undo=false,keys:string[]=[]){
    const base=session
    if(!base||busy||base.config.pin!==config.pin)return
    const body=lines.some(line=>line.length)?{...config,lines}:config
    load('apply',async signal=>({...checked(base.options,config,await api.run(body,signal),lines),node}),keys,undo,()=>original)
  }
  function apply(config:Config,keys:string[]){adopt(checkpoint(config,session?.node),false,keys)}
  function undo(){const last=history.at(-1);if(last)adopt(last,true)}
  function play(command:string) {
    const base = session
    if (!base || busy) return
    const body = append(base,command)
    if (api.demo && !api.demo.supports(body)) return
    const n=base.node,record=tape
    if(record?.lines[n][base.lines[n].length]===command)return seek(body.lines[n].length)
    const branch=!!record&&record.lines[n].length>base.lines[n].length
    const other=record?.lines.some((l,i)=>i!==n&&l.length!==base.lines[i].length)
    load(branch?'apply':'step',async signal=>{
      const next={...checked(base.options,base.config,await api.run(body,signal),body.lines),node:n}
      if(other&&record){
        const lines=record.lines.map((l,i)=>i===n?body.lines[n]:l)
        nextTape={...checked(base.options,base.config,await api.run({...base.config,lines},signal),lines),node:n}
      }
      return next
    },[],false,()=>nextTape)
    let nextTape:Session|undefined
  }
  function switchSide(node:number) {
    if (!session || busy || api.demo || !session.run.states[node]) return
    pause();viewer=false;session={...session,node}
    stack=[]
  }
  function probe(body:RunBody) {
    if (api.demo) load('probe',async signal=>{await api.run(body,signal);return undefined})
  }
  async function fullscreen() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen()
      else await document.documentElement.requestFullscreen()
    } catch { problem='浏览器未允许全屏。' }
  }
  onMount(()=>{
    open()
    const controller=new AbortController()
    for (const kind of ['party','enemy'] as const) {
      void api.images(kind,controller.signal).then(map=>{
        if (!controller.signal.aborted) images={...images,[kind]:map}
      })
    }
    return ()=>{pause();controller.abort();['load','step','probe','apply'].forEach(k=>requests.cancel(k))}
  })
</script>

{#if session}
  {const stage=$derived(session.run.stage)}
  {const s=$derived(session.run.states[session.node])}
  <svelte:boundary>
    <main aria-busy={busy}>
      <header class="top">
        <h1><Icon name="logo" size={32}/>太卜司</h1>
        <Sections current="battle" go={page=>{if(page!=='battle')show(page,Math.max(0,s.party.findIndex(m=>m.id===s.active)))}}/>
        {#if api.demo}<button class="demo" onclick={()=>show('demo')}>模拟模式<Icon name="down" size={14}/></button>
        {:else}<span class="connected">本机 Rust · 模型 {session.config.pin[0]}</span>{/if}
        <nav aria-label="战场工具">
          <button aria-label={api.demo?'默认阵容':'队伍与编队'} title="队伍与编队 (T)" onclick={()=>show('team')}><Icon name="people"/><span>{api.demo?'默认阵容':'编队'}</span></button>
          <button aria-label="重新开局" title="重新开局" onclick={()=>show('reset')}><Icon name="reset"/></button>
          <button aria-label="操作说明" title="操作说明 (?)" onclick={()=>show('help')}><Icon name="help"/></button>
          {#if document.fullscreenEnabled}<button aria-label="切换全屏" title="切换全屏" onclick={fullscreen}><Icon name="full"/></button>{/if}
        </nav>
      </header>
      <Board {session} {images} {busy} {play} {show} demo={api.demo} blocked={!!panel || !!problem} {pause} {toggle} {seek} {playing} bind:speed bind:viewer total={full?.lines[session.node].length??0}/>
    </main>
    {#each stack as page, i (i)}
      {#if page==='card'||page==='cones'||page==='relics'}
        <Archive {session} {api} {images} {apply} start={page} slot={card} {close} battle={()=>stack=[]}/>
      {:else}
      <Sheet title={titles[page]} {close} compact={['reset','demo','help'].includes(page)}>
        {#if page==='axis'}
          <Inspect {api} session={full??session} current={session} {seek} {restore} {adopt} undo={history.length?undo:undefined} planner={()=>show('planner')}/>
        {:else if page==='planner'}
          <Planner {api} {session} {adopt} stock={stock?.characters} editTeams={()=>show('lineup')} stage={()=>show('stage')}/>
        {:else if page==='lineup'}
          <Lineup {session} {adopt} stock={stock?.characters}/>
        {:else if page==='stock'}
          {#await import('../features/inventory/Backpack.svelte')}<p>加载背包…</p>{:then module}
            <module.default {session} {api} {adopt} bind:stock lineup={()=>show('lineup')} planner={()=>show('planner')}/>
          {:catch}<p role="alert">背包加载失败，请重新打开。</p>{/await}
        {:else if page==='tools'}
          {#await import('../features/Tools.svelte')}<p>加载工具…</p>{:then module}
            <module.default {session} {api} {show} {seek} {restore} {trial}/>
          {:catch}<p role="alert">工具加载失败，请重新打开。</p>{/await}
        {:else if page==='team'}
          {#if !api.demo}<div class="lab"><div class="pair"><button onclick={()=>show('lineup')}>手动编队</button><button onclick={()=>show('planner')}>AI 搜轴</button></div></div>{/if}
          {#each session.run.states as team, index}
            <h3>{sides[team.side]} · {index===session.node?'当前查看':'待切换'} · 已行动 {session.lines[index].length} 步</h3>
            <div class="lineup">
              {#each team.party as p, slot}
                <button disabled={index!==session.node} onclick={()=>show('card',slot)}><Portrait src={images.party.get(p.id)} name={p.name}/>{p.name}</button>
              {/each}
            </div>
            {#if !api.demo && index!==session.node}<button class="secondary" onclick={()=>switchSide(index)}>切换至{sides[team.side]}</button>{/if}
          {/each}
          {#if !api.demo}<p>模型 {session.config.pin[0]} · 目录 {Object.keys(session.options.roster).length} 个角色 ID{session.config.pin[0]==='4'?' · 核心机制近似':''}</p>{/if}
          <p>{session.config.worn?'已应用模拟配装':'合成装备'}。可在角色页配置光锥、遗器与星魂。</p>
          <button class="primary" onclick={()=>show('reset')}>使用默认阵容开局</button>
        {:else if page==='stage'}
          <h3>{stage.name} · 第 {stage.floor} 层</h3><p>分期 {stage.period}　种子 {stage.seed}</p><p>{stage.env}</p>
          {#if !api.demo}<StageSetup {session} {api} start={config=>apply(config,[])}/>{/if}
          {#each s.enemies as e}<h3>{e.key.toUpperCase()} · {e.name}　Lv.{e.level}</h3><p>生命 {number(e.hp)} / {number(e.maximum)}　韧性 {e.tough} / {e.maxTough}</p>{/each}
        {:else if page==='demo' && api.demo}
          <p>仅回放本地样例。点普通攻击，双击 E1，再按 R 检查行动。以下按钮单独提交错误样例，不改当前战场。</p>
          {#each api.demo.failures as f}<button class="secondary" onclick={()=>probe(f.body)}>{f.label}</button>{/each}
        {:else if page==='reset'}
          <p>使用默认阵容从头开始？成功后将清空各队行动轴、采纳历史和配装草稿。</p>
          {#if !api.demo}<button class="secondary" onclick={()=>session && apply(session.config,[])}>保留当前配装重新开局</button>{/if}
          {#if !api.demo}{@render models()}{/if}
          <div class="tabs"><button onclick={close}>取消</button><button class="primary" onclick={open}>确认开局</button></div>
        {:else if page==='help'}
          <p>先点招式，再单击头像选目标。再点同一招或双击目标头像即可释放。手机上连续轻点两次也可以。</p>
          <p>F 普通攻击　E 战技　Q 当前角色终结技<br/>1–4 按队伍从左到右选择队员终结技<br/>A / D 切换可选目标，按原键释放<br/>选好队员终结技后也可按 Q 释放<br/>Esc 取消选招或逐层返回</p>
          <p>W 暂不释放终结技　R 行动轴、编辑与回放<br/>T 编队与切换　C 角色与配装　M 关卡详情</p>
          {#if !api.demo}<p>P AI 搜轴与自动配队　B 背包与配装<br/>在“更多工具”查看单靶演练和数据版本。</p>{/if}
          {#if !api.demo}<p>未选招时空格播放或暂停，← / → 逐步定位。中途改出另一招会接管本队，可在行动轴撤销。</p>{/if}
          <p>强化普攻一至三档：Z / X / V，再按同键释放。金环按角色的能量或专属资源显示。R 打开行动轴，可导入本机回放。</p>
          <p>默认模型 4 使用原版核心机制近似，部分星魂和联动未覆盖。可在重新开局时选择其他模型。</p>
          {#if api.demo}<p>演示只支持第一步对 E1 普攻。点击「模拟模式」可测试错误恢复。</p>{/if}
        {/if}
      </Sheet>
      {/if}
    {/each}
    {#if problem}
      <Sheet title="操作未完成" close={()=>problem=''} compact>
        <p role="alert">{problem}</p><p>已保留上次成功的战场与行动轴。</p>
        <button class="primary" onclick={()=>problem=''}>返回战场</button>
      </Sheet>
    {/if}
    {#snippet failed(_,reset)}<div class="splash">界面显示失败，已保留本次进度。<button class="secondary" onclick={reset}>重新显示</button></div>{/snippet}
  </svelte:boundary>
{:else}
  <div class="splash"><Icon name="logo" size={48}/><h2>太卜司</h2>
    {#if problem}<p role="alert">{problem}</p>{#if !api.demo}{@render models()}{/if}<button class="primary" onclick={open}>重新连接</button>
    {:else}<p role="status">正在读取默认阵容…</p>{/if}
  </div>
{/if}
{#snippet models()}
  <label class="modelSelect">战斗模型<select bind:value={model}>
    <option value={4}>4 · 全角色核心近似</option><option value={3}>3 · 扩展阵容</option><option value={2}>2 · 经典阵容</option>
  </select></label>
{/snippet}
<style>
  .modelSelect{display:flex;align-items:center;gap:12px;margin:16px 0}.modelSelect select{font:inherit;color:var(--ink);background:#172740;border:1px solid #4e6783;border-radius:6px;min-height:42px;min-width:0;padding:0 8px}
</style>
