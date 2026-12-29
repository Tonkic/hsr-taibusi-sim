<script lang="ts">
  import {onDestroy} from 'svelte'
  import type {ApiClient} from '../../api/client.ts'
  import type {Budget,Value} from '../../api/schema.ts'
  import {Requests,type Session} from '../../app/session.ts'
  import {budgets,planCandidate,summary,exportRun,describeCommand,type Adopt,type Position} from '../axis/planning.ts'
  import {allocation,type allocated,type Stock} from './stock.ts'
  let {api,session,stock,looks,borrow,unknown,cap,count,adopt}:{api:ApiClient;session:Session;stock:Stock;looks:Value<typeof allocated>;borrow:boolean;unknown:boolean;cap:number;count:'item'|'copy';adopt:Adopt}=$props()
  type Trial={title:string;candidate:Position;rank:number[];passed:boolean}
  let budget=$state<Budget>('balanced'),progress=$state(''),error=$state(''),trials=$state.raw<Trial[]>([]),best=$state.raw<Trial>()
  const gate=new Requests()
  function cancel(){gate.cancel('tiers');progress=''}
  onDestroy(cancel)
  function search(){
    trials=[];best=undefined;error=''
    gate.latest('tiers',async signal=>{
      let winner:Trial|undefined
      const outfits=looks.variants.flatMap(v=>[v,...v.alternatives]).sort((a,b)=>a.gold-b.gold)
      for(const [i,look] of outfits.entries()){
        if(winner?.passed&&outfits[i-1].gold<look.gold)break
        progress=`第 ${i+1} 套 · ${look.gold} 金 · ${look.style}`
        const {config,lines}=allocation(session,stock,look,borrow,unknown)
        const body={...config,allocated:true,lines,auto:false,cap,countBy:count,budget}
        const v=await api.plan(body,signal)
        signal.throwIfAborted()
        const trial={title:`${look.style} · ${summary(v.result)} · ${v.search.engine}`,candidate:planCandidate(session,body,v),rank:v.search.resultRank,passed:v.result.passed}
        trials=[...trials,trial]
        const prev=winner?.rank??[],j=trial.rank.findIndex((n,k)=>n!==prev[k])
        if(!winner||j>=0&&trial.rank[j]>prev[j])winner=trial
      }
      return winner
    },v=>best=v,m=>error=m,()=>progress='')
  }
</script>
<small>下方静态评分不等于通关。逐档搜轴会试完同金数备选，在首个达标档停止。</small>
{#if progress}<small role="status">{progress}</small><button onclick={cancel}>取消逐档搜轴</button>
{:else}<div class="pair"><select aria-label="逐档预算" bind:value={budget}>{#each Object.entries(budgets) as [k,v]}<option value={k}>{v}</option>{/each}</select><button onclick={search}>从低金逐档搜轴</button></div>{/if}
{#if error}<p role="alert">{error}</p>{/if}
{#each trials as trial}
  <details open={best===trial}><summary>{best===trial?'优选 · ':''}{trial.title}</summary>
    <div class="commands">{#each trial.candidate.lines as line,i}<b>队伍 {i+1} · {line.length} 步</b>{#each line as code,j}<div>{j+1}　{describeCommand(code,session)}</div>{/each}{/each}</div>
    <div class="pair"><button onclick={()=>exportRun(trial.candidate)}>导出候选回放</button><button class="primary" onclick={()=>adopt(trial.candidate)}>采纳分配与行动轴</button></div>
  </details>
{/each}
