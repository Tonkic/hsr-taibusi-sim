import test from 'node:test'
import assert from 'node:assert/strict'
import type {Archive,Member,RelicSet} from '../src/api/schema.ts'
import {candidates,change,compare,details,emptyFit,mains,outfit,undo} from '../src/features/inventory/fitting.ts'
import {label,setEffect} from '../src/features/dossier/labels.ts'
import {adjust,hits,mainChoice,maxStep,preset,valid} from '../src/features/inventory/tuning.ts'
import {buildFor} from '../src/features/inventory/loadout.ts'
import {draftId} from '../src/features/inventory/fitting.ts'
import {recommend} from '../src/features/inventory/recommend.ts'

const piece={id:'61021',name:'帽',rarity:5,slot:'HEAD',art:null,mainGroup:'51',subGroup:'5',maxLevel:15}
const set:RelicSet={id:'102',name:'快枪手',kind:'cavern',bonuses:[],params:[],pieces:[{...piece,id:'55003',rarity:4},piece]}
const data:Archive={release:'',characters:[],cones:[],sets:[set],mainAffixes:{51:[{id:1,property:'HPDelta',base:112.896,step:39.5136}]},subAffixes:{5:[{id:8,property:'CriticalChanceBase',base:.02592,step:.0032400002}]}}
const team=['A','B'].map((id,i)=>({id,loadout:{relics:[{id:piece.id,level:15-i,main:1,subs:[{id:8,count:2,step:2-i}]}]}})) as Member[]

test('source identity, original growth IDs and levels, no rolled guide stats',()=>{
  const pool=candidates(data.sets,team)
  assert.equal(pool.length,3)
  assert.equal(new Set(pool.map(c=>c.key)).size,3)
  const [a,b,sample]=pool
  assert.equal(sample.piece.id,piece.id)
  assert.deepEqual(details(data,sample),[])
  assert.equal(mains(data,sample)[0].property,'HPDelta')
  assert.deepEqual(details(data,a).map(s=>s.text),['705.6','5.8%'])
  assert.deepEqual(details(data,b).map(s=>s.text),['666.1','5.5%'])
  assert.ok(Math.abs(compare(data,a,b)[0].delta!+39.5136)<1e-8)
  assert.equal(details({...data,subAffixes:{}},a)[1].text,'—')
})
test('relic labels keep the unit on the value; only extra substat rolls count as hits',()=>{
  assert.deepEqual(['HPAddedRatio','AttackAddedRatio','DefenceAddedRatio','SpeedAddedRatio'].map(label),['生命值','攻击力','防御力','速度'])
  assert.equal(setEffect({...set,bonuses:[[{type:'AttackAddedRatio',value:.12}]]},0),'攻击力 +12%')
  const [a]=candidates([set],team)
  const rolled=(count:number)=>({...a,item:{...a.item!,subs:[{id:8,count,step:0}]}})
  assert.deepEqual(details(data,a).map(r=>r.hits),[undefined,1])
  assert.deepEqual([1,2,4,0,1.5].map(n=>details(data,rolled(n))[1].hits),[0,1,3,undefined,undefined])
  const row=compare(data,rolled(1),rolled(4))[1]
  assert.deepEqual([row.beforeHits,row.afterHits],[0,3])
  assert.equal(details({...data,subAffixes:{}},a)[1].hits,undefined)
})
test('isolated preview, empty slots, undo and original restoration do not mutate team or samples',()=>{
  const before=structuredClone(team), pool=candidates([set],team)
  const [a,b,sample]=pool,base=emptyFit()
  const swap=change(base,'HEAD',b.key,a),off=change(swap,'HEAD',null,a)
  assert.deepEqual(outfit(pool,'A',off.changes),[])
  assert.equal(outfit(pool,'A',undo(off).changes)[0],b)
  assert.equal(outfit(pool,'A',undo(undo(off)).changes)[0],a)
  assert.deepEqual(change(swap,'HEAD',a.key,a).changes,{})
  const trial=change(base,'HEAD',sample.key)
  assert.equal(outfit(pool,'C',trial.changes)[0],sample)
  assert.deepEqual(outfit(pool,'C',base.changes),[])
  assert.equal(outfit(pool,'B',base.changes)[0],b)
  assert.deepEqual(team,before)
})

test('custom +15: independent rolls, legal ranges, exclusions and undo',()=>{
  const [sample]=candidates([set],[])
  const sub=[...data.subAffixes[5],{id:7,property:'SpeedDelta',base:2,step:.3},
    {id:2,property:'AttackDelta',base:16.935019,step:2.116877},
    {id:6,property:'DefenceAddedRatio',base:.0432,step:.0054},
    {id:5,property:'AttackAddedRatio',base:.034560002,step:.0043200003}]
  const def={...sub[3],id:2}
  const table={...data,mainAffixes:{51:[...data.mainAffixes[51],def]},subAffixes:{5:sub}}
  const initial=preset(table,sample)!
  assert.equal(initial.level,15);assert.equal(hits(initial),4);assert.ok(valid(table,sample,initial))
  const boosted=adjust(initial,0,'hits',1)
  assert.equal(hits(boosted),5);assert.equal(adjust(boosted,1,'hits',1),boosted)
  const i=initial.subs.findIndex(s=>s.id===7)
  const single=adjust(initial,i,'hits',-1)
  assert.equal(adjust(single,i,'hits',-1),single);assert.ok(!valid(table,sample,single))
  const low=adjust(single,i,'value',-1),high=adjust(single,i,'value',1)
  assert.equal(adjust(low,i,'value',-1),low);assert.equal(adjust(high,i,'value',1),high)
  assert.deepEqual([low,single,high].map(item=>details(table,{...sample,item})[i+1].text),['2','2.3','2.6'])
  assert.equal(maxStep(boosted.subs[0]),6)
  const swapped=mainChoice(initial,def,sub)
  assert.ok(valid(table,sample,swapped));assert.ok(swapped.subs.every(s=>s.id!==6))
  assert.ok(!valid(table,sample,{...initial,subs:initial.subs.with(0,initial.subs[1])}))
  const trial=change(emptyFit(),'HEAD',{key:sample.key,item:initial})
  const next=change(trial,'HEAD',{key:sample.key,item:boosted})
  assert.equal(outfit([sample],'A',next.changes)[0].item,boosted)
  assert.equal(outfit([sample],'A',undo(next).changes)[0].item,initial)
  assert.equal(sample.item,undefined)
})

test('equipment snapshots detach rolls and cone; long trials retain the first undo',()=>{
  const pool=candidates([set],team),key=draftId(team,'A')
  let fit=emptyFit()
  for(let i=0;i<40;i++)fit=change(fit,'HEAD',i%2?pool[1].key:null,pool[0])
  const book={settings:{[key]:{eidolon:3,cone:{id:'21003',level:40,rank:2}}},drafts:{[key]:fit},filters:{}}
  const copy=buildFor(team,'A',pool,book)
  assert.equal(copy.relics[0].level,14);assert.equal(copy.eidolon,3)
  copy.relics[0].subs[0].step=0;copy.cone!.rank=5
  assert.equal(pool[1].item!.subs[0].step,1);assert.equal(book.settings[key].cone.rank,2)
  assert.equal(fit.undo.length,40)
  while(fit.undo.length)fit=undo(fit)
  assert.deepEqual(fit,emptyFit())
})

test('partial guide trials preserve the other ring, undo exactly and reject missing pieces',()=>{
  const sub=['CriticalChanceBase','CriticalDamageBase','SpeedDelta','AttackAddedRatio'].map((property,i)=>({property,id:i+1,base:1,step:.1}))
  const table={...data,subAffixes:{5:sub}},pool=candidates([set],team)
  const previous=change(emptyFit(),'NECK','guide:63016')
  const before=structuredClone({previous,pool})
  const plan={release:'',digest:'',id:'A',branch:0,combinations:[{sets:{'102':1}}],build:{
    name:'',version:'',notes:[],subText:'',substats:[[{stat:'SpeedDelta'}]],cones:[],mains:{},panel:[],gear:[]}}
  const draft=recommend(table,pool,previous,plan,0)
  assert.equal(draft.changes.NECK,previous.changes.NECK)
  const head=outfit(pool,'A',draft.changes)[0]
  assert.equal(head.item?.level,15);assert.equal(head.item?.subs[0].id,3)
  assert.deepEqual(undo(draft),previous)
  plan.combinations[0].sets['102']=2
  assert.throws(()=>recommend(table,pool,previous,plan,0),/件数不匹配/)
  assert.deepEqual({previous,pool},before)
})
