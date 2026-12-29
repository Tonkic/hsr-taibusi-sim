<script lang="ts">
  import type { Demo } from '../../api/client.ts'
  import { append, type Session } from '../../app/session.ts'
  import Icon from '../../design/Icon.svelte'
  import Portrait from './Portrait.svelte'
  import type { Images } from '../../media/index.ts'
  import { elements, number, queue, ratio } from './display.ts'
  import { available, enhanced, preview, skills, transition, type Input } from './targeting.ts'
  import {sides} from '../axis/planning.ts'
  let {session,images,busy,blocked,demo,show,play,pause,toggle,seek,playing,speed=$bindable(),viewer=$bindable(),total}:{session:Session;images:Images;busy:boolean;blocked:boolean;demo?:Demo;
    pause:()=>void;toggle:()=>void;seek:(step:number)=>void;playing:boolean;speed:number;viewer:boolean;total:number;
    show:(page:'card'|'stage'|'team'|'help'|'axis'|'planner'|'stock'|'tools',slot?:number)=>void;play:(command:string)=>void} = $props()
  let s = $derived(session.run.states[session.node])
  let stage = $derived(session.run.stage)
  let steps = $derived(session.lines[session.node].length)
  // Each new session (including a side switch or restart) starts with a preview, never a pending cast.
  let selection = $derived({aim:preview(session.run.states[session.node]),notice:''})
  let aim = $derived(selection.aim)
  let actor = $derived(s.party.find(p=>p.id===aim.actor))
  let target = $derived(aim.target)
  let canWait = $derived(s.choices.includes('wait'))
  const outcomes:Record<string,string>={win:'胜利',loss:'战败',timeout:'已到时限',exhausted:'行动耗尽'}
  let selected = $derived(target==='*'?'全体':s.enemies.find(e=>e.key===target)?.name ?? s.party.find(p=>p.id===target)?.name)
  let choice = $derived(aim.choices.find(c=>c.target===target))
  let supported = $derived(!demo || !choice || demo.supports(append(session,choice.command)))
  let ultimates = $derived(s.party.flatMap((p,slot)=>available(s,'ult',p.id).length?[{p,slot}]:[]))
  let boosts=$derived(enhanced.filter(t=>available(s,t.kind).length))
  const valid = (id:string)=>aim.choices.some(c=>c.target===id)
  function input(event:Input) {
    if (busy || blocked) return
    pause()
    const next=transition(s,aim,event)
    if (next.command && !supported) {
      selection={aim:{...aim,tap:undefined},notice:'此组合暂无样例，请选普通攻击与 E1。'}
      return
    }
    selection={aim:next.aim,notice:next.notice ?? ''}
    if (next.command) play(next.command)
  }
  function point(target:string,event:MouseEvent) {
    input({type:'target',target,time:event.detail>0?event.timeStamp:undefined})
  }
  function clearTap() {
    if (aim.tap!==undefined) selection={...selection,aim:{...aim,tap:undefined}}
  }
  $effect(()=>{if (blocked || busy) clearTap()})
  function keydown(e:KeyboardEvent) {
    if (blocked || busy || e.defaultPrevented || e.isComposing || e.keyCode===229 || e.altKey || e.metaKey || e.ctrlKey ||
      (e.shiftKey && e.key!=='?') || (e.target instanceof HTMLElement && (e.target.isContentEditable || e.target.closest('dialog,input,textarea,select')))) return
    const key=e.key.toUpperCase()
    if (e.repeat) {
      if (key==='ENTER' || key===' ') e.preventDefault()
      return
    }
    const skill=[...skills,...boosts].find(skill=>skill.key===key)
    if (skill) input({type:'skill',kind:skill.kind})
    else if (/^[1-4]$/.test(key)) input({type:'skill',kind:'ult',slot:Number(key)-1})
    else if (key==='A'||key==='D') input({type:'cycle',direction:key==='D'?1:-1})
    else if (key==='W' && canWait) play('wait')
    else if (key==='ESCAPE') input({type:'cancel'})
    else if(!demo&&total&&!aim.armed&&key===' '&&!(e.target instanceof HTMLElement&&e.target.closest('button')))toggle()
    else if(!demo&&total&&!aim.armed&&(key==='ARROWLEFT'||key==='ARROWRIGHT'))seek(steps+(key==='ARROWLEFT'?-1:1))
    else if (key==='C') show('card',Math.max(0,s.party.findIndex(p=>p.id===s.active)))
    else if (key==='R') show('axis')
    else if (!demo && key==='P') show('planner')
    else if (!demo && key==='B') show('stock')
    else if (key==='T') show('team')
    else if (key==='M') show('stage')
    else if (key==='?') show('help')
    else return
    e.preventDefault()
  }
</script>
<svelte:window onkeydown={keydown} onblur={()=>{clearTap();pause()}}/>
<section class="arena" aria-label="战场">
  <div class="stage">
    <div><button onclick={()=>show('stage')}>{stage.name} <Icon name="down" size={16}/></button><span>第 {stage.floor} 层 · {sides[s.side]}{stage.scope==='single'?' · 单怪':''}</span></div>
    <div class="metrics"><span>波次 <b>{s.wave} / {s.waves}</b></span><span>轮次 <b>{s.cycles}</b></span><span><b>{s.av.toFixed(2)}</b> AV</span></div>
    <div class="damage">累计伤害 <strong>{number(s.damage)}</strong></div>
  </div>
  <aside aria-label="行动队列，剩余 AV">
    <small>行动序列 <span>AV</span></small>
    {#each queue(s) as entry (entry.enemy?entry.name:entry.lookup)}
      <div class={['turn',{now:entry.now,hostile:entry.enemy}]}>
        <Portrait src={(entry.enemy?images.enemy:images.party).get(entry.lookup)} name={entry.name}/>
        <span>{entry.name}</span><b>{entry.now?'当前':entry.eta}</b>
      </div>
    {/each}
  </aside>
  <div class="foes">
    {#each s.enemies as e,i (e.key)}
      {const center=$derived(s.enemies.length===3 && i===1)}
      {const aimed=$derived(target===e.key)}
      <button class={['enemy',{center}]} aria-label={`${e.key.toUpperCase()} ${e.name} 生命 ${number(e.hp)}`} aria-pressed={aimed}
        disabled={busy || !valid(e.key)} onclick={event=>point(e.key,event)}>
        <span class="nameplate">
          <span class="enemyName"><b>{e.key.toUpperCase()}</b>{e.name} <small>Lv.{e.level}</small></span>
          <span class="bar tough"><i style:width={ratio(e.tough,e.maxTough)}></i></span>
          <span class="bar red"><i style:width={ratio(e.hp,e.maximum)}></i></span>
          <span class="health">{number(e.hp,0)} <span>/ {number(e.maximum,0)}</span></span>
          <span class="weak">{#each e.weak as el}<span class={el} title={elements[el] ?? el}><Icon name={el} size={16}/></span>{/each}</span>
        </span>
        <span class="model"><Portrait large src={images.enemy.get(e.name)} name={e.name}/>
          {#if aimed}<span class="lock"><Icon name="target" size={24}/>锁定</span>{/if}
        </span>
      </button>
    {/each}
  </div>
</section>
<section class="deck" aria-label="队伍和指令">
  <div class="party">
    {#each s.party as p,slot (p.id)}
      {const active=$derived(p.id===s.active)}
      {const gauge=$derived(p.mechanics?.gauge||'能量')}
      <button class={['member',{active,ally:p.id===target}]} aria-label={`${p.name} ${active?'当前行动':''} 生命 ${number(p.current)} ${gauge} ${p.energy}`} title={`${p.name} · ${gauge} ${p.energy}/${p.energy_cap}`}
        aria-pressed={valid(p.id)?p.id===target:undefined} disabled={busy || (aim.armed && !valid(p.id))}
        onclick={event=>{if(valid(p.id))point(p.id,event);else show('card',slot)}}>
        {#if active}<span class="badge">行动中</span>{/if}
        <span class="ring" style:--energy={ratio(p.energy,p.energy_cap)}><Portrait src={images.party.get(p.id)} name={p.name}/></span>
        <span class="identity"><span class={p.element}><Icon name={p.element} size={17}/></span><span class="shortName">{p.name}</span></span>
        <span class="bar hp"><i style:width={ratio(p.current,p.hp)}></i></span>
        <span class="values"><b>{number(p.current,0)}</b><small>{#if gauge==='能量'}<Icon name="bolt" size={13}/>{:else}<span>{gauge}</span>{/if}{number(p.energy,0)}</small></span>
        {#if p.resourceInfo}<span class="personal" title={p.resourceInfo.label}>{p.resourceInfo.value}/{p.resourceInfo.cap}</span>{/if}
      </button>
    {/each}
  </div>
  <div class="command">
    <div class="who" aria-live="polite"><b>{actor?.name ?? outcomes[s.outcome] ?? (canWait?'终结技时机':'等待')}</b>
      {#if target}<Icon name="arrow" size={16}/><span>{selected ?? target} {s.enemies.some(e=>e.key===target)?target.toUpperCase():''}</span>{/if}
      <div class="sp">战技点 <i></i><strong>{s.sp}</strong><small>/ {s.spCap??5}</small></div>
    </div>
    {#if ultimates.length}
      <div class="ultimates" role="group" aria-label="队员终结技">
        {#each ultimates as {p,slot} (p.id)}
          <button disabled={busy} aria-label={`${slot+1} ${p.name}终结技`} aria-pressed={aim.armed && aim.kind==='ult' && aim.actor===p.id}
            onclick={()=>input({type:'skill',kind:'ult',slot})}><Icon name="bolt" size={14}/>{slot+1} {p.name}</button>
        {/each}
      </div>
    {/if}
    {#if boosts.length}
      <div class="ultimates boosts" role="group" aria-label="强化普通攻击">
        {#each boosts as t}
          <button data-skill={t.kind} disabled={busy} aria-keyshortcuts={t.key} aria-pressed={aim.armed&&aim.kind===t.kind}
            onclick={()=>input({type:'skill',kind:t.kind})}>{t.name}<kbd>{t.key}</kbd></button>
        {/each}
      </div>
    {/if}
    <div class="actions">
      {#each skills as skill}
        {const pressed=$derived(aim.armed && aim.kind===skill.kind)}
        {const usable=$derived(pressed || available(s,skill.kind).length>0)}
        {#if canWait && !s.active && skill.kind==='basic'}
          <button data-skill="wait" disabled={busy} aria-keyshortcuts="W" onclick={()=>play('wait')}>暂不释放<kbd>W</kbd></button>
        {:else}
        <button data-skill={skill.kind} aria-pressed={pressed} aria-keyshortcuts={skill.key} disabled={busy || !usable}
          title={!usable?`当前没有可用的${skill.name}`:pressed?'再次点击释放':`选择${skill.name}`}
          onclick={()=>input({type:'skill',kind:skill.kind})}>
          <Icon name={skill.kind==='ult'?'bolt':skill.kind} size={23}/>{skill.name}<kbd>{skill.key}</kbd>
        </button>
        {/if}
      {/each}
      {#if canWait && s.active}<button data-skill="wait" disabled={busy} aria-keyshortcuts="W" onclick={()=>play('wait')}>暂不释放<kbd>W</kbd></button>{/if}
    </div>
    <small class="hint" role="status">
      {#if busy}等待战场更新…
      {:else if !s.choices.length}
        {session.run.result.complete?(session.run.result.passed?'目标达成':'目标未达成'):'本队暂无行动'} · 可检查行动轴或切队
      {:else if selection.notice}{selection.notice}
      {:else if !supported}此组合暂无样例，请选普通攻击与 E1。
      {:else if canWait && !aim.armed}点队员释放终结技，或按 W 暂不释放。
      {:else if aim.armed && target==='*'}目标为全体，再点同一招或按原键释放。
      {:else if aim.armed}再点同一招或双击目标释放<span>A / D 切目标　Esc 取消</span>
      {:else if !target && !ultimates.length}当前没有可用招式
      {:else}{demo?'模拟仅支持普攻 E1':'点招式选招，再点一次释放'}<span>A / D 切目标　1–4 终结技</span>{/if}
    </small>
  </div>
</section>
<footer>
  {#if viewer}
    <div class="player">
      <button aria-label="回到开局" onclick={()=>seek(0)}>↤</button>
      <button aria-label="后退一步" disabled={!steps} onclick={()=>seek(steps-1)}>‹</button>
      <button onclick={toggle}>{playing?'暂停':'播放'}</button>
      <button aria-label="前进一步" disabled={steps>=total} onclick={()=>seek(steps+1)}>›</button>
      <input aria-label="回放进度" type="range" min="0" max={total} value={steps} onchange={e=>seek(+e.currentTarget.value)}/>
      <span>{steps}/{total}</span><button aria-label="回放倍速" onclick={()=>speed=speed===4?0.5:speed*2}>{speed}×</button>
      <button aria-label="关闭播放栏" onclick={()=>{pause();viewer=false}}>×</button>
    </div>
  {:else}
  <button class="axis" onclick={()=>show('axis')}><Icon name="axis"/>行动轴 <kbd>R</kbd></button>
  {#if !demo}
    <button class="planLink" aria-keyshortcuts="P" onclick={()=>show('planner')}>AI 搜轴 <kbd>P</kbd></button>
    <button class="stockLink" aria-keyshortcuts="B" onclick={()=>show('stock')}>背包 <kbd>B</kbd></button>
    <button class="toolsLink" aria-label="更多工具" title="更多工具" onclick={()=>show('tools')}>•••</button>
  {/if}
  <div class="track"><i></i></div>
  {#if s.punchlines || s.effectivePunchlines || s.ahaEta!=null}<small class="aha">笑点 {s.punchlines??0}{s.effectivePunchlines!=null && s.effectivePunchlines!==s.punchlines?`（有效 ${s.effectivePunchlines}）`:''}{s.ahaEta!=null?` · 阿哈 ${number(s.ahaEta)} AV`:''}</small>{/if}
  {#if steps}
    <button class="record" onclick={()=>show('axis')}>第 {steps} 步<span>{s.log.find(x=>x.step===steps)?.text}</span><strong>{number(s.damage)}</strong> 检查 <Icon name="arrow" size={16}/></button>
  {:else}<span class="empty">开局 · 等待首次行动</span>{/if}
  {/if}
</footer>
<style>
  .player{display:flex;align-items:center;gap:clamp(2px,1vw,14px);width:100%;color:var(--ink);font-variant-numeric:tabular-nums}.player button{flex:none;min-width:clamp(26px,6vw,46px);min-height:40px;color:var(--gold)}.player input{flex:1;min-width:24px;accent-color:var(--gold)}@media(max-width:390px){.player{font-size:12px}.player button{padding:0 2px}}
</style>
