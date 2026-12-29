import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import type {RelicSet} from '../src/api/schema.ts'
import {setEffect} from '../src/features/dossier/labels.ts'
import {cavernText} from '../src/features/dossier/setText.ts'

const json=(path:string)=>JSON.parse(readFileSync(path,'utf8'))
const {active}=json('../data/current.json')
assert.match(active,/^[a-f0-9]{64}$/)
const table=json(`../data/releases/${active}/sets.json`)
function set(id:string):RelicSet{
  const s=table[id]
  return {id,name:s.name_zh,kind:s.kind,pieces:[],bonuses:s.properties,
    params:[2,4].map(n=>s.nanoka_effects?.[n]?.parameters??[])}
}

test('all active cavern tiers have descriptions, including conditional four-piece effects',()=>{
  const ids=Object.keys(table).filter(id=>table[id].kind==='cavern')
  assert.equal(ids.length,35)
  for(const id of ids){
    const s=set(id)
    assert.equal(s.bonuses.length,2)
    for(const index of [0,1]){
      const text=setEffect(s,index)
      assert.ok(text.length>0)
      assert.doesNotMatch(text,/暂无|NaN|undefined|\{\d|\+-/,s.name)
      assert.equal(text.includes('测试版参考'),id==='135',s.name)
      if(index===1)assert.equal(cavernText(s,index),text,s.name)
    }
  }
})

test('thresholds, stacking, refresh conditions and negative speed use the proper parameter slots',()=>{
  const four=(id:string)=>setEffect(set(id),1)
  assert.match(four('101'),/恢复 1 个战技点/)
  assert.match(four('106'),/不超过.*50%.*8%.*5 点能量/)
  assert.match(four('111'),/16%.*恢复 3 点能量/)
  assert.match(four('115'),/6%.*8 层.*3 回合.*下次.*移除/)
  assert.match(four('117'),/4%.*2 \/ 3.*8%.*12%.*翻倍.*1 回合/)
  assert.match(four('119'),/150%.*10%.*250%.*超击破.*15%/)
  assert.match(four('124'),/速度 -8%.*低于 110 \/ 95.*20%.*32%.*忆灵/)
  assert.match(four('130'),/120 \/ 160.*10%.*18%.*首次.*10%.*不可叠加/)
  assert.match(four('132'),/28%.*助燃.*15%.*2 回合.*攻击后可再次触发/)
  assert.match(four('133'),/16%.*3 回合.*10 点.*12%.*3 回合/)
  const changed={...set('119'),params:[[],[1.3,2.2,.08,.11]]}
  assert.match(setEffect(changed,1),/130%.*8%.*220%.*11%/)
  assert.equal(cavernText({...changed,params:[[],[1.3]]},1),undefined)
  assert.equal(cavernText({...set('135'),params:[[],[.12]]},1),undefined)
  assert.equal(cavernText(set('301'),0),undefined)
})
