import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import type { State } from '../src/api/schema.ts'
import { preview, transition, type Input } from '../src/features/battle/targeting.ts'

const {cases}=JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8'))
const [upper,lower]:State[]=cases.find((c:{case:string})=>c.case==='opening').response.states
const basic={type:'skill',kind:'basic'} as const
const skill={type:'skill',kind:'skill'} as const
const cancel={type:'cancel'} as const
const ult=(slot?:number):Input=>({type:'skill',kind:'ult',slot})
const tap=(target:string,time:number):Input=>({type:'target',target,time})
const left={type:'cycle',direction:-1} as const
const right={type:'cycle',direction:1} as const
function sequence(s:State,...events:Input[]) {
  let aim=preview(s)
  const commands=[]
  for (const event of events) {
    const next=transition(s,aim,event)
    aim=next.aim
    if (next.command) commands.push(next.command)
  }
  return {aim,commands}
}

test('preview, single click, timeout, different targets, skill changes, Esc and cycling never combine taps',()=>{
  const first=tap('e1',100),second=tap('e1',250)
  for(const events of [[first,second],[first,basic,second],[basic,first,tap('e1',600)],
    [basic,first,tap('e2',200),second],[basic,first,skill,basic,second],
    [basic,first,cancel,basic,second],[basic,first,left,right,second],
    [basic,first,tap('1013',200),second]]) {
    assert.deepEqual(sequence(upper,...events).commands,[])
  }
  assert.deepEqual(sequence(upper,basic,first,second,tap('e1',300)).commands,['1202:basic:e1'])
  assert.deepEqual(sequence(upper,skill,tap('1013',100),tap('1013',300)).commands,['1202:skill:1013'])
})
test('cycle only legal targets, retain enemy and ally across switches, second press casts',()=>{
  assert.equal(sequence(upper,basic,left).aim.target,'e3')
  assert.equal(sequence(upper,skill,left,right).aim.target,'1002')
  const events=[basic,right,skill,right,cancel]
  const {aim}=sequence(upper,...events)
  assert.equal(aim.armed,false);assert.equal(aim.target,'e2')
  assert.deepEqual(sequence(upper,...events,skill,skill).commands,['1202:skill:1013'])
  assert.deepEqual(sequence(lower,basic,right,skill,skill).commands,['1206:skill:e2'])
})
test('synthetic ult commands: fixed slots, actor switch, same slot or Q, wildcard and empty choices',()=>{
  const s={...upper,choices:['1105:ult:*','1202:ult:1013','1002:ult:e1','1002:ult:e3']}
  assert.equal(sequence(s,ult(1)).aim.armed,false)
  assert.deepEqual(sequence(s,ult(),ult()).commands,['1202:ult:1013'])
  assert.deepEqual(sequence(s,ult(2),ult(0),right,ult()).commands,['1002:ult:e3'])
  assert.deepEqual(sequence(s,ult(0),ult(0)).commands,['1002:ult:e1'])
  assert.deepEqual(sequence(s,ult(3),left,right,ult(3)).commands,['1105:ult:*'])
  assert.deepEqual(sequence({...s,choices:['wait']},basic,skill,ult(),ult(1),left,right).commands,[])
})

test('enhanced attacks keep independent choices, targeting and confirmation',()=>{
  const s={...upper,active:'1213',choices:['1213:basic:e1','1213:basic1:e1','1213:basic2:e1','1213:basic3:e1','1213:basic3:e3']}
  for(const kind of ['basic1','basic2','basic3'] as const){
    const action={type:'skill',kind} as const
    assert.deepEqual(sequence(s,basic,action,action).commands,[`1213:${kind}:e1`])
    assert.deepEqual(sequence(s,action,right,action).commands,[`1213:${kind}:${kind==='basic3'?'e3':'e1'}`])
    assert.deepEqual(sequence(s,action,cancel,action).commands,[])
  }
})
