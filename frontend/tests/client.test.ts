import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { ApiClient, ApiError } from '../src/api/client.ts'
import { append, checked, Requests } from '../src/app/session.ts'
import { matcher, mock, type Sample } from './mock/match.ts'

const {cases,pin}:{cases:Sample[],pin:string} = JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8'))
const api = new ApiClient(mock(cases))

test('C0 options → opening → step → inspect; keep both axes', async () => {
  const o = await api.options()
  assert.equal(o.pin,pin)
  assert.equal(api.defaults(o).goal,'clear')
  const config = {...api.defaults(o),goal:'zero'}
  const s = checked(o,config,await api.run(config))
  const first = s.run.states[0]
  assert.deepEqual([first.active,first.sp,first.choices[0]],['1202',3,'1202:basic:e1'])
  assert.throws(() => append(s,'wait'),ApiError)
  const body = append(s,first.choices[0])
  assert.deepEqual(s.lines,[[],[]])
  assert.deepEqual(body.lines,[['1202:basic:e1'],[]])
  const result = await api.run(body)
  assert.throws(() => checked(o,config,result),ApiError)
  const next = checked(o,config,result,body.lines).run.states[0]
  assert.deepEqual([next.active,next.sp],['1002',4])
  const snapshot = structuredClone(body)
  const step = await api.inspect({...body,edit:{mode:'inspect',node:0,index:0}})
  assert.deepEqual([step.before.sp,step.after.sp,step.damage],[3,4,12345.67])
  assert.deepEqual(body,snapshot)
  for (const bad of [{...config,pin:'stale'}, {...config,lines:[['wait'],[]]}]) {
    await assert.rejects(api.run(bad),{status:422})
    assert.deepEqual(next.commands,body.lines[0])
  }
})

test('method, path, semantic object keys, ordered arrays and unknown requests', async () => {
  const match = matcher(cases)
  assert.equal(match('GET','/lab/options',{}),undefined)
  assert.equal(match('POST','/lab/axis',{}),undefined)
  const body = {...api.defaults(await api.options()),goal:'zero'}
  assert.equal(match('POST','/lab/run',Object.fromEntries(Object.entries(body).reverse()))?.case,'opening')
  await assert.rejects(api.run({...body,teams:body.teams.toReversed()}),{status:404})
  await assert.rejects(api.run({...body,seed:Infinity}),/无效数字/)
})

test('text errors, malformed 200, offline and timeout', async () => {
  for (const status of [400,403,409,413,422,500,503]) {
    await assert.rejects(new ApiClient(async()=>new Response('oops',{status})).options(),{status})
  }
  for (const text of ['<html>', '{}', 'null']) await assert.rejects(new ApiClient(async()=>new Response(text)).options(),/有效/)
  await assert.rejects(new ApiClient(async()=>{throw new TypeError()}).options(),/无法连接/)
  const slow = new ApiClient(async()=>{await new Promise(r=>setTimeout(r,30));return Response.json({})},undefined,5)
  await assert.rejects(slow.options(),/超时/)
})

test('latest wins across success, late failure and closed view', async () => {
  const gate = new Requests()
  const results:string[] = []
  const emit = (s:string) => results.push(s)
  const load = (p:Promise<string>) => gate.latest('load',()=>p,emit,emit,()=>results.push('done'))
  const a = Promise.withResolvers<string>()
  const b = Promise.withResolvers<string>()
  const pending = [load(a.promise),load(b.promise)]
  await load(Promise.resolve('new'))
  a.resolve('stale'); b.reject(new ApiError('failed'))
  const closed = load(Promise.resolve('closed'))
  gate.cancel('load')
  await Promise.all([...pending,closed])
  assert.deepEqual(results,['new','done'])
})

test('1.0.0-g1.1: targets, alternate seed and ordered summon changes', async () => {
  // The G1 fixtures use the frozen input to contracts/v1/build.cjs, not the expanded RC.
  const schema = JSON.parse(readFileSync('../contracts/v1/g1.json','utf8'))
  assert.equal(schema.info.version,'1.0.0-g1.1')
  const extra = JSON.parse(readFileSync('../contracts/v1/examples/additional.json','utf8'))
  assert.equal(extra.pin,pin)
  const other = new ApiClient(mock(extra.cases))
  for (const c of extra.cases) {
    const actual = await (c.path==='/lab/options' ? other.targets(c.body) : c.path==='/lab/run' ? other.run(c.body) : other.inspect(c.body))
    assert.deepEqual(actual,c.response)
    if ('resourceChanges' in actual && c.case==='summon-inspect') {
      assert.deepEqual(actual.resourceChanges.map(r=>[r.before,r.after]),[[5,8],[8,3]])
    }
  }
})

test('RC panel validates the returned actor and the current run fixture supports worn equipment',async()=>{
  const schema=JSON.parse(readFileSync('../contracts/v1/openapi.json','utf8'))
  assert.ok(schema.paths['/panel'].post && schema.paths['/lab/run'].post)
  const {cases}=JSON.parse(readFileSync('../contracts/v1/examples/extended.json','utf8'))
  const panel=cases.find((c:Sample)=>c.path==='/panel'),run=cases.find((c:Sample)=>c.path==='/lab/run')
  const rc=new ApiClient(mock(cases))
  assert.deepEqual(await rc.panel(panel.body),panel.response)
  assert.deepEqual(await rc.run(run.body),run.response)
  await assert.rejects(new ApiClient(async()=>Response.json({...panel.response,id:'0'})).panel(panel.body),/不一致/)
})
