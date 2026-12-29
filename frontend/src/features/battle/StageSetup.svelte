<script lang="ts">
  import type {Session} from '../../app/session.ts'
  import type {Config,Target} from '../../api/schema.ts'
  import type {ApiClient} from '../../api/client.ts'
  import {remap,rosterName,sides} from '../axis/planning.ts'
  let {session,api,start}:{session:Session;api:ApiClient;start:(config:Config)=>void}=$props()
  let base=$derived(session.config),period=$derived(base.period),floor=$derived(base.floor),goal=$derived(base.goal),seed=$derived(base.seed)
  let scope=$derived(base.scope??'both'),stage=$derived(session.options.periods.find(p=>p.id===period))
  let star=$derived(stage?.starFloors.includes(floor)),turbulence=$derived(base.turbulence??0),blessings=$derived({...base.blessings})
  let targets=$state.raw<Target[]>([]),chosen=$state(0),error=$state(''),retry=$state(0)
  let target=$derived(targets[chosen]),sideIds=$derived(scope==='both'?[0,1]:scope==='triple'?[0,1,2]:scope==='single'?[target?.side??0]:[['upper','lower','third'].indexOf(scope)])
  let teams=$derived(remap(session,sideIds)),ids=$derived(teams.flat().map(p=>p.id))
  let missing=$derived(ids.filter(id=>base.worn&&!base.worn[id]))
  function reset(){
    if(stage && !stage.floors.includes(floor))floor=stage.floors[0]
    if(!star&&['triple','third'].includes(scope))scope='both'
    if((goal==='zero'&&stage?.mode!=='maze')||(goal==='stars'&&scope==='single')||(goal==='bonus'&&scope!=='triple'))goal='clear'
  }
  $effect(()=>{
    void retry
    error='';targets=[];chosen=0
    if(scope!=='single')return
    const abort=new AbortController()
    api.targets({pin:base.pin,period,floor},abort.signal).then(r=>{
      if(abort.signal.aborted)return
      targets=r.targets;chosen=Math.max(0,targets.findIndex(t=>t.side===base.side&&t.wave===base.wave&&t.target===base.target))
    },e=>{if(!abort.signal.aborted)error=e.message})
    return ()=>abort.abort()
  })
  function submit(){
    const single=scope==='single'?target:undefined
    const config:Config={...base,period,floor,scope,goal,seed,teams,pool:ids,auto:false,
      side:single?.side,wave:single?.wave,target:single?.target,blessings,turbulence:period==='1037'?turbulence:0}
    if(base.worn){
      const worn={...base.worn}
      for(const id of missing)worn[id]={id,level:80,training:'max',eidolon:0,cone:null,relics:[]}
      config.worn=worn
    }
    start(config)
  }
</script>
<form class="lab" onsubmit={e=>{e.preventDefault();submit()}}>
  <small>本场目标 · {session.run.result.rule}</small>
  <label>分期<select value={period} onchange={e=>{period=e.currentTarget.value;blessings={};reset()}}>
    {#each session.options.periods as p}<option value={p.id}>{p.id} · {p.name}</option>{/each}
  </select></label>
  <label>层数<select value={floor} onchange={e=>{floor=+e.currentTarget.value;reset()}}>{#each stage?.floors??[] as n}<option value={n}>第 {n} 层</option>{/each}</select></label>
  <label>推演范围<select value={scope} onchange={e=>{scope=e.currentTarget.value;reset()}}>
    <option value="both">双队整关</option><option value="upper">仅上半</option><option value="lower">仅下半</option>
    {#if star}<option value="triple">星启三队</option><option value="third">仅第三队</option>{/if}<option value="single">指定单怪</option>
  </select></label>
  {#if scope==='single'}
    <label>敌方目标<select bind:value={chosen}>{#each targets as t,i}<option value={i}>{sides[t.side]} · 波次 {t.wave+1} · E{t.target+1} {t.name} · {t.hp} HP</option>{/each}</select></label>
    {#if error}<p role="alert">{error}</p><button type="button" onclick={()=>retry++}>重读目标</button>{/if}
  {/if}
  {#each sideIds as side,i}
    <div class="stripline"><b>{sides[side]}</b>　{teams[i].map(p=>rosterName(session,p.id)).join(' · ')||'没有空闲队员，请先调整编队'}</div>
    {#if session.options.blessings[period]?.[side]?.length && base.pin[0]!=='1'}
      <label>节点增益<select aria-label={`${sides[side]}增益`} value={blessings[side]??''} onchange={e=>blessings={...blessings,[side]:e.currentTarget.value}}><option value="">默认</option>{#each session.options.blessings[period][side] as name}<option>{name}</option>{/each}</select></label>
    {/if}
  {/each}
  <label>目标<select bind:value={goal}><option value="clear">通关</option>{#if scope!=='single'}<option value="stars">满星</option>{/if}
    {#if stage?.mode==='maze'}<option value="zero">零轮</option>{/if}{#if scope==='triple'}<option value="bonus">额外目标</option>{/if}
  </select></label>
  <label>种子<input type="number" min="0" max="2147483647" step="1" required bind:value={seed}/></label>
  {#if period==='1037'}<label>紊流伤害<input type="number" min="0" max="10000000" required bind:value={turbulence}/></label>{/if}
  {#if missing.length}<strong>新增队员 {missing.map(id=>rosterName(session,id)).join('、')} 将使用空装。</strong>{/if}
  <small>沿用相同节点的队伍与已应用配装。确认开局后清空行动轴。</small>
  <button class="primary" disabled={(scope==='single'&&!target)||teams.some(t=>!t.length)}>按此设置重新开局</button>
</form>
