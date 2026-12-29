import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {checked} from '../src/app/session.ts'
import type {Plan,PlanBody,Edited,EditBody} from '../src/api/schema.ts'
import {planCandidate,editCandidate} from '../src/features/axis/planning.ts'
import {allocation,mergeStock,optimizedCopy,sampleStock} from '../src/features/inventory/stock.ts'

const {cases}=JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8'))
const sample=(key:string)=>cases.find((x:{case:string})=>x.case===key)
const {body,response}=sample('step'),{lines,...config}=body
const session=checked(sample('options').response,config,response,lines)
test('a planner suggestion must replay the exact prefix with verified, eligible teams',()=>{
  const pool=session.config.teams.flat().map(p=>p.id)
  const q:PlanBody={...body,pool,auto:false,budget:'fast',cap:8}
  const v:Plan={...response,lines,teams:config.teams,search:{verified:true}}
  assert.deepEqual(planCandidate(session,q,v).lines,lines)
  assert.throws(()=>planCandidate(session,q,{...v,search:{...v.search,verified:false}}))
  assert.throws(()=>planCandidate(session,{...q,pool:pool.slice(1)},v))
  assert.throws(()=>planCandidate(session,{...q,lines:[['wait'],[]]},v))
  assert.throws(()=>planCandidate(session,q,{...v,teams:v.teams.toReversed()}))
  const edit:EditBody={...body,edit:{node:0,index:0,mode:'optimize',budget:'fast',continue:false}}
  assert.throws(()=>editCandidate(session,edit,{state:response.states[0],lines:[lines[0],['wait']]} as Edited))
})

test('cone-only import previews without mutating prior builds, counts or physical identities',()=>{
  const base=sampleStock(session),original=structuredClone(base)
  const only={...base,cones_only:true,characters:{},relics:[],source:'光锥清单',cones:base.cones.slice(0,1)}
  assert.deepEqual(mergeStock(only,base.release).characters,{})
  const stock=mergeStock(only,base.release,base)
  assert.equal(stock.relics,base.relics);assert.equal(stock.cones.length,1)
  assert.ok(Object.values(stock.characters).every(b=>!b.cone))
  assert.deepEqual(Object.keys(base.characters),Object.keys(stock.characters))
  assert.deepEqual(base,original);assert.throws(()=>mergeStock(only,'other',base))
})

test('separate copies of one template are allowed; duplicate indexes, unknown and conflicting owners are not interchangeable',()=>{
  const stock=sampleStock(session),worn=stock.characters
  const members=Object.keys(worn).map(id=>({id,cone:stock.cones.findIndex(c=>c.owner===id),relics:stock.relics.flatMap((r,i)=>r.owner===id?[i]:[])}))
  const assign=(borrow=false,unknown=false)=>allocation(session,stock,{worn,members},borrow,unknown)
  assert.deepEqual(assign().config.worn,worn)
  const a=members[0],b=members[1],old=b.cone
  b.cone=a.cone;assert.throws(()=>assign(true,true));b.cone=old
  const i=a.relics[0],r=stock.relics[i];r.unidentified_owner=true
  assert.throws(()=>assign(true));assign(false,true);r.conflict=true;assert.throws(()=>assign(true,true))
  r.conflict=false;r.unidentified_owner=false;r.owner=b.id;assert.throws(()=>assign());assign(true)
  assert.throws(()=>optimizedCopy(stock,a.id,Array(6).fill(i),true))
  b.relics[0]=i;assert.throws(()=>assign(true,true))
})
