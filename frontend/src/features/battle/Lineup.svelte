<script lang="ts">
  import type {Build,Config,PickUnit} from '../../api/schema.ts'
  import type {Session} from '../../app/session.ts'
  import {checkpoint,rosterName,sides,type Adopt} from '../axis/planning.ts'
  let {session,stock,adopt}:{session:Session;stock?:Record<string,Build>;adopt:Adopt}=$props()
  let source=$derived(session.config.worn?'current':'example'),worn=$derived(source==='stock'?stock:source==='current'?session.config.worn:undefined)
  let teams=$derived(session.config.teams.map(team=>team.map(p=>({...p}))))
  let ranks=$derived({...session.config.eidolons}),query=$state('')
  let ids=$derived(teams.flat().map(p=>p.id)),roster=$derived(session.options.roster)
  let available=$derived(Object.keys(roster).filter(id=>(!worn||worn[id])&&[id,rosterName(session,id),roster[id][0].role].some(t=>t.includes(query.trim()))))
  let problem=$derived(teams.some(team=>!team.length)?'每队至少一名角色':new Set(ids).size!==ids.length?'跨队不能重复用人':worn&&ids.some(id=>!worn?.[id])?'所选来源缺少部分队员，请更换或移除对应成员':'')
  function update(i:number,team:PickUnit[]){teams=teams.with(i,team)}
  function start(){
    if(problem)return
    const config:Config={...session.config,auto:false,pool:ids,teams:teams.map(t=>t.map(p=>worn?{id:p.id}:{...p})),
      equipment:worn?'inventory':'example',eidolons:worn?undefined:{...ranks},worn:worn?Object.fromEntries(ids.map(id=>[id,worn![id]])):undefined}
    adopt(checkpoint(config,session.node))
  }
</script>
<div class="lab lineupEdit">
  <label>装备来源<select bind:value={source}><option value="example">合成配装</option>{#if session.config.worn}<option value="current">本场模拟配装</option>{/if}{#if stock}<option value="stock">导入库存 · 当前穿戴</option>{/if}</select></label>
  <input type="search" aria-label="筛选编队角色" bind:value={query} placeholder="筛选候选：角色名、ID 或定位"/>
  {#each teams as team,i}
    <h3>{sides[session.run.states[i].side]}　<small>{team.length} / 4</small></h3>
    {#each team as pick,j}
      <div class="stripline">
        <div class="row"><select aria-label={`队伍${i+1}位置${j+1}`} value={pick.id} onchange={e=>update(i,team.with(j,{id:e.currentTarget.value}))}>
          {#each [pick.id,...available.filter(id=>id!==pick.id)] as id}<option value={id}>{rosterName(session,id)} · {id}</option>{/each}
        </select><button aria-label={`上移${rosterName(session,pick.id)}`} disabled={!j} onclick={()=>update(i,team.with(j-1,pick).with(j,team[j-1]))}>↑</button>
        <button aria-label={`移除${rosterName(session,pick.id)}`} onclick={()=>update(i,team.toSpliced(j,1))}>移除</button></div>
        {#if !worn}
          <div class="row"><select aria-label={`${pick.id}配装`} value={pick.variant??0} onchange={e=>update(i,team.with(j,{...pick,variant:+e.currentTarget.value}))}>
            {#each roster[pick.id]??[] as v,k}<option value={k}>{v.cone||'无光锥'} · {v.gold} 金</option>{/each}
          </select>
          {#if session.config.pin[0]!=='1'}<select style="max-width:90px" aria-label={`${pick.id}星魂`} value={ranks[pick.id]??0} onchange={e=>ranks={...ranks,[pick.id]:+e.currentTarget.value}}>{#each [0,1,2,3,4,5,6] as n}<option value={n}>{n} 星魂</option>{/each}</select>{/if}</div>
        {:else}<small>{worn[pick.id]?`星魂 ${worn[pick.id].eidolon} · ${worn[pick.id].relics.length} 件遗器`:'无对应配装'}</small>{/if}
      </div>
    {/each}
    {#if team.length<4}<select aria-label={`添加队伍${i+1}角色`} onchange={e=>{if(e.currentTarget.value)update(i,[...team,{id:e.currentTarget.value}]);e.currentTarget.value=''}}><option value="">＋ 添加角色</option>{#each available.filter(id=>!ids.includes(id)) as id}<option value={id}>{rosterName(session,id)} · {id}</option>{/each}</select>{/if}
  {/each}
  {#if problem}<p role="alert">{problem}</p>{/if}
  <small>开局成功后清空各队行动轴，不改动原库存和试穿草稿。</small>
  <button class="primary" disabled={!!problem} onclick={start}>确认编队并开局</button>
</div>
<style>.stripline{display:grid;gap:6px}</style>
