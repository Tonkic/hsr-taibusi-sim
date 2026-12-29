<script lang="ts">
  import {onDestroy} from 'svelte'
  import type {ApiClient} from '../api/client.ts'
  import {ApiError} from '../api/client.ts'
  import {guards,type Value} from '../api/schema.ts'
  import {Requests,type Session} from '../app/session.ts'
  import {saveJson,summary,sides,exportRun} from './axis/planning.ts'
  import {number} from './battle/display.ts'
  let {api,session,show,seek,restore,trial}:{api:ApiClient;session:Session;show:(page:'planner'|'lineup'|'stock'|'stage'|'axis')=>void;seek:(n:number)=>void;restore:(file:File)=>void;trial?:import('../api/schema.ts').Build}=$props()
  let expanded=$derived(!!trial)
  function dress(){
    if(!trial)return
    work(async signal=>{
      const scene=source.trim()?JSON.parse(source):await api.preset('/duo',signal)
      if(!Array.isArray(scene.team))throw new ApiError('请选择单靶场景，而非回放')
      let member=scene.team.find((m:{id:string})=>String(m.id)===trial!.id)
      if(!member)scene.team.push(member={})
      Object.assign(member,trial,{equipment_mode:'static'})
      return JSON.stringify(scene,null,2)
    },v=>{source=v;playing=false;result=undefined})
  }
  const resources={'/data/avatars':'角色头像','/data/dossier':'角色图鉴','/data/cones':'光锥图鉴','/data/endgame':'终局档案','/data/enemy-icons':'敌人图标'}
  let resource=$state<keyof typeof resources>('/data/avatars'),playing=$state(false),speed=$state(1)
  $effect(()=>{
    if(!playing||!result)return
    const end=result.frames.length-1,next=index+1
    const timer=setTimeout(()=>{index=next;playing=next<end},600/speed)
    return ()=>clearTimeout(timer)
  })
  function preset(path:Parameters<ApiClient['preset']>[0]){
    playing=false
    work(signal=>api.preset(path,signal),v=>{
      const json=JSON.stringify(v,null,2)
      if(path.startsWith('/lab-'))restore(new File([json],path))
      else {source=json;result=undefined}
    })
  }
  function sync(){
    const body=resource==='/data/endgame'||resource==='/data/enemy-icons'?{}:{active:version!.active}
    reset();work(signal=>api.tool(resource,body,record,signal),v=>notice=`${resources[resource]} · ${v.matched??v.count??v.levels??'—'} 条，请重新载入核对。`)
  }
  const {shape,record,text,num,maybe,list,dict}=guards
  const classic=shape({replay:shape({scenario:record,result:record}),frames:list(shape({av:num,hp:num,toughness:num,damage:num,heal:num,sp:num,breaks:num}))})
  const status=shape({active:text,previous:maybe(text),counts:dict(num),profiles:num,kits:list(text)})
  const check=shape({active:text,ticket:maybe(text),changed:list(text),errors:dict(text),rules_changed:list(text)})
  const staged=shape({candidate:text,changed_profiles:list(text),counts:dict(num),changes:record})
  let result=$state.raw<Value<typeof classic>>(),source=$state(''),index=$state(0),frame=$derived(result?.frames[index])
  let version=$state.raw<Value<typeof status>>(),checked=$state.raw<Value<typeof check>>(),candidate=$state.raw<Value<typeof staged>>()
  let channel=$state('live'),confirm=$state(''),busy=$state(false),error=$state(''),notice=$state('')
  const gate=new Requests()
  function cancel(){gate.cancel('tool');busy=false}
  onDestroy(cancel)
  function work<T>(read:(signal:AbortSignal)=>Promise<T>,done:(value:T)=>void){
    error='';notice='';busy=true
    gate.latest('tool',read,done,msg=>error=msg,()=>busy=false)
  }
  function load(file:File){playing=false;work(async()=>file.text(),v=>{source=v.replace(/^\uFEFF/,'');result=undefined})}
  function run(){
    playing=false;result=undefined
    work(async signal=>{
      let body:unknown
      try{body=JSON.parse(source)}catch{throw new ApiError('请先选择或粘贴场景 / 单靶回放 JSON')}
      if(!record(body)||body.format==='star-lab-1')throw new ApiError('交互回放请在行动轴中打开')
      return api.tool('/run',body,classic,signal)
    },v=>{result=v;index=v.frames.length-1})
  }
  function reset(){checked=undefined;candidate=undefined;confirm=''}
  function inspect(){reset();work(signal=>api.tool('/data/status',{},status,signal),v=>version=v)}
  function compare(){
    reset();const active=version!.active
    work(async signal=>{
      const v=await api.tool('/data/check',{active,channel},check,signal)
      if(v.active!==active)throw new ApiError('当前版本已变化，请重读状态')
      return v
    },v=>checked=v)
  }
  function stage(){
    const ticket=checked?.ticket
    if(!ticket||!version)return
    const active=version.active
    work(signal=>api.tool('/data/stage',{active,ticket},staged,signal),v=>candidate=v)
  }
  function switchData(){
    const active=version?.active,target=confirm==='apply'?candidate?.candidate:version?.previous
    if(!active||!target||!confirm)return
    const apply=confirm==='apply',ticket=checked?.ticket
    if(apply&&!ticket)return
    reset();version=undefined
    work(signal=>api.tool(apply?'/data/apply':'/data/rollback',{active,target,confirm:true,...(apply?{ticket}:{})},status,signal),v=>{
      version=v;notice='数据已切换，请先导出当前回放，再重新开局获取新指纹。旧轴不可直接沿用。'
    })
  }
</script>
<div class="lab">
  <div class="brief"><small>当前战果 · {session.run.result.rule}</small><strong>{summary(session.run.result)}</strong>
    {#each session.run.states as state}<small>{sides[state.side]} · {state.commands.length} 步 · {number(state.damage)} 伤害 · {number(state.av)} AV</small>{/each}
    <div class="pair"><button onclick={()=>show('planner')}>AI 搜轴</button><button onclick={()=>show('lineup')}>手动编队</button><button onclick={()=>show('stock')}>背包与配装</button><button onclick={()=>show('stage')}>关卡设置</button><button onclick={()=>show('axis')}>编辑与回放</button><button onclick={()=>exportRun(session)}>导出当前回放</button></div>
  </div>
  <details><summary>本场事件日志</summary><div class="commands">{#each session.run.states[session.node].log as log}<button onclick={()=>seek(log.step)}>{log.step} · {log.av} AV　{log.text}　{number(log.amount)}</button>{:else}<small>本队暂无事件。</small>{/each}</div></details>
  <details><summary>交互推演示例</summary><small>按原模型复算，成功后替换战场和草稿。</small><fieldset disabled={busy}><div class="pair"><button onclick={()=>preset('/lab-stars.json')}>打开满星示例</button><button onclick={()=>preset('/lab-zero.json')}>打开零轮示例</button></div></fieldset></details>
  <details bind:open={expanded} ontoggle={e=>{if(!e.currentTarget.open)playing=false}}><summary>单靶演练与经典回放</summary>
    <fieldset disabled={busy}>
      <small>使用独立的单靶引擎。可打开本机场景（如 examples/duo.json）或单靶回放，不替换交互战场。</small>
      <div class="pair"><button onclick={()=>preset('/duo')}>载入双人预设</button><button onclick={()=>preset('/multihit')}>载入多段预设</button></div>
      <input aria-label="单靶文件" type="file" accept=".json,application/json" onchange={e=>{const f=e.currentTarget.files?.[0];if(f)load(f)}}/>
      <textarea aria-label="单靶 JSON" bind:value={source} oninput={()=>{playing=false;result=undefined}}></textarea>
      {#if trial}<button onclick={dress}>应用试装 {trial.id}（留空用双人预设）</button>{/if}
      <button class="primary" onclick={run}>运行单靶</button>
      {#if result&&frame}
        <div class="brief verdict"><b>第 {index+1} / {result.frames.length} 帧 · {number(frame.av)} AV</b>
          <input type="range" aria-label="单靶帧" min="0" max={result.frames.length-1} bind:value={index} oninput={()=>playing=false}/>
          <div class="pair"><button disabled={!index} onclick={()=>{playing=false;index--}}>上一帧</button><button disabled={index===result.frames.length-1} onclick={()=>{playing=false;index++}}>下一帧</button>
            <button disabled={result.frames.length<2} onclick={()=>{if(index===result!.frames.length-1)index=0;playing=!playing}}>{playing?'暂停':'播放'}</button><button onclick={()=>speed=speed===4?0.5:speed*2}>{speed}×</button></div>
          <p>伤害 {number(frame.damage)} · 治疗 {number(frame.heal)}<br/>目标生命 {number(frame.hp)} · 韧性 {frame.toughness}<br/>击破 {frame.breaks} 次 · 战技点 {frame.sp}</p>
          <button onclick={()=>result&&saveJson('star-classic.json',result.replay)}>导出单靶回放</button>
        </div>
      {/if}
    </fieldset>
  </details>
  <details><summary>数据中心 · 版本与更新</summary>
    <fieldset disabled={busy}>
      <small>读取状态不联网。检查和准备可能联网；切换或回滚会改变服务的活动数据。断线后请先重读状态，勿重复提交。</small>
      <button onclick={inspect}>读取本机数据状态</button>
      {#if version}
        <div class="stripline">活动版本　{version.active}<br/>上个版本　{version.previous??'无'}</div>
        <small>角色 {version.counts.characters} · 光锥 {version.counts.light_cones} · 评分档案 {version.profiles} · 遗器 {version.counts.relics}</small>
        <details><summary>手动同步本机资料</summary><small>需要联网，将更新本机缓存。终局档案可能改变推演指纹，请先导出回放。</small>
          <select aria-label="同步项目" bind:value={resource}>{#each Object.entries(resources) as [path,title]}<option value={path}>{title}</option>{/each}</select>
          <button onclick={sync}>确认联网同步{resources[resource]}</button>
        </details>
        <label>来源渠道<select bind:value={channel} onchange={reset}><option>live</option><option>latest</option><option>playsage</option></select></label>
        <button onclick={compare}>联网检查更新</button>
        {#if checked}
          <p>数据变化：{checked.changed.join('、')||'无'}<br/>规则变化：{checked.rules_changed.join('、')||'无'}</p>
          {#each Object.entries(checked.errors) as [k,v]}<p role="alert">{k}：{v}</p>{/each}
          {#if checked.ticket&&!candidate}<button onclick={stage}>下载并校验候选，不切换</button>{/if}
        {/if}
        {#if candidate}<p>候选 {candidate.candidate} · 评分档案变化 {candidate.changed_profiles.length}</p><details><summary>变更明细</summary><pre>{JSON.stringify(candidate.changes,null,2)}</pre></details><button onclick={()=>confirm='apply'}>准备切换</button>{/if}
        {#if version.previous}<button onclick={()=>confirm='rollback'}>准备回滚</button>{/if}
        {#if confirm}<strong>将切换到 {confirm==='apply'?candidate?.candidate:version.previous}，现有指纹可能失效。</strong><div class="pair"><button onclick={()=>confirm=''}>取消</button><button class="primary" onclick={switchData}>确认{confirm==='apply'?'切换':'回滚'}</button></div>{/if}
      {/if}
    </fieldset>
  </details>
  {#if busy}<small role="status">处理中…关闭页面不能撤回已提交的数据切换。</small><button onclick={cancel}>停止等待</button>{/if}
  {#if error}<p role="alert">{error}</p>{/if}{#if notice}<p role="status">{notice}</p>{/if}
</div>
