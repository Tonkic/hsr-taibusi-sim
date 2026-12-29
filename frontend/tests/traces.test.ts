import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {graph,lineage,type Trace} from '../src/features/dossier/graph.ts'
import {describe} from '../src/features/dossier/traceText.ts'

const json=(file:string)=>JSON.parse(readFileSync(file,'utf8'))
const {active}=json('../data/current.json')
assert.match(active,/^[0-9a-f]{64}$/)
const table=(name:string)=>json(`../data/releases/${active}/${name}.json`)
const actors=table('characters'),trees=table('character_skill_trees'),skills=table('character_skills')
const ids=(id:string):string[]=>actors[id].skill_trees.filter((k:string)=>k.slice(0,-3)===id)
const radius=({point}:Trace)=>point>=9&&point<=18?4.3:6.2

test('every active character: exact prerequisites, unobstructed lines, distinct in-bounds nodes',()=>{
  let nodes=0,links=0
  for(const id of Object.keys(actors)){
    const traces=ids(id).map(key=>({...trees[key],point:Number(trees[key].anchor.slice(5)),links:trees[key].pre_points})) as Trace[]
    const {pos,edges}=graph(traces)
    nodes+=traces.length;links+=edges.length
    assert.deepEqual(edges.map(e=>[e.from.id,e.to.id]),traces.flatMap(t=>t.links.map(p=>[p,t.id])),id)
    for(const t of traces){
      const [x,y]=pos[t.point]
      assert.ok(Math.min(x,y,100-x,100-y)>radius(t),t.id)
      const path=lineage(traces,t)
      assert.ok(path.has(t.id)&&t.links.every(p=>path.has(p)))
      for(const u of traces){
        if(t===u)continue
        const [a,b]=pos[u.point]
        assert.ok(Math.hypot(x-a,y-b)>radius(t)+radius(u)+2,`${t.id} overlaps ${u.id}`)
      }
      for(const {from,to} of edges){
        if(from===t||to===t)continue
        const [a,b]=pos[from.point],[c,d]=pos[to.point]
        const f=Math.min(1,Math.max(0,((x-a)*(c-a)+(y-b)*(d-b))/((c-a)**2+(d-b)**2)))
        assert.ok(Math.hypot(x-a-f*(c-a),y-b-f*(d-b))>radius(t)+1,`${from.id} → ${to.id} crosses ${t.id}`)
      }
    }
    if(id==='1202') assert.deepEqual([...lineage(traces,traces.find(t=>t.id==='1202203')!)],['1202203','1202202','1202101'])
  }
  console.log(`${Object.keys(actors).length} characters, ${nodes} traces, ${links} prerequisite links`)
})

test('annotated skills and abilities resolve at every base level; never invent missing parameters',()=>{
  let count=0,levels=0
  for(const id of ['1002','1003','1013','1103','1105','1106','1110','1202','1206']){
    for(const key of ids(id)){
      const t=trees[key]
      if(+t.anchor.slice(5)>8)continue
      const row=skills[t.level_up_skills[0]?.id]??t
      for(let i=0;i<t.max_level;i++){
        const notes=describe(row.id,row.params[i])
        assert.ok(notes&&!/[{}]|NaN|undefined/.test(notes),`${row.id} Lv.${i+1}`);levels++
      }
      count++
    }
  }
  assert.equal(count,72); console.log(`${count} notes, ${levels} level previews`)
  const text=(id:string,i=0)=>describe(id,skills[id].params[i])
  assert.match(text('110603'),/60%.*100%.*30%.*2 回合/)
  assert.match(text('120202',9),/3 回合.*50%.*25%.*40%/)
  assert.match(text('120203'),/50 点.*20%.*2 回合/)
  assert.match(text('110502',9),/10.5%.*280.*7.2%.*192.*2 回合/)
  assert.match(text('111004',9),/2 回合.*3.6%.*96.*4.5%.*120/)
  assert.match(text('110302',9),/140%.*60%.*80%.*2 回合.*104%/)
  assert.match(text('120603',9),/320%.*2 回合.*30%.*50%/)
  assert.match(text('100302',9),/200%.*80%/)
  assert.equal(describe('100302',[1]),'');assert.equal(describe('unknown',[1]),'')
})
