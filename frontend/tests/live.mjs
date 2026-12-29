import assert from 'node:assert/strict'
import { readFileSync, mkdirSync } from 'node:fs'
import { preview } from 'vite'
import { browser, isolated } from './harness.mjs'

const load=path=>JSON.parse(readFileSync(path,'utf8'))
const reference=process.env.STAR_TEST_REFERENCE
const base=load(reference || '../contracts/v1/examples/demo.json')
const extra=load('../contracts/v1/examples/additional.json')
const extended=load('../contracts/v1/examples/extended.json')
const server=await preview({logLevel:'error'})
const url='http://127.0.0.1:15175'
const b=await browser()
mkdirSync('reports',{recursive:true})
const post=(path,body,origin=url)=>fetch(url+path,{method:'POST',headers:{'Content-Type':'application/json',...(origin?{Origin:origin}:{})},body:JSON.stringify(body)})
async function contract(){
  const cases=[...base.cases,...extra.cases,...extended.cases.filter(c=>['panel','inventory','score','lab/axis','lab/allocate','lab/run','multihit'].includes(c.case))]
  for(const c of cases){
    const res=await post(c.path,c.body)
    assert.equal(res.status,c.status,c.case)
    const data=await res.json()
    if(!reference && base.cases.includes(c)) {
      // Compare only real invariants; the demo's fabricated stats are not a live baseline.
      if(c.case==='options') assert.equal(data.pin,base.pin)
      else if(c.case==='opening') assert.equal(data.states[0].active,'1202')
      else if(c.case==='step') assert.equal(data.states[0].sp,4)
      else if(c.case==='inspect') assert.deepEqual([data.before.sp,data.after.sp],[3,4])
      else assert.equal(typeof data.error,'string')
      continue
    }
    if(c.case==='options'){
      assert.equal(data.pin,base.pin)
      data.periods.forEach((p,i)=>{assert.equal(typeof p.live,'boolean');p.live=c.response.periods[i].live})
    }
    assert.deepEqual(data,c.response,c.case)
  }
  for(const origin of ['', 'http://127.0.0.1:15174'])assert.equal((await post('/lab/options',{},origin)).status,403)
  assert.equal((await post('/lab/options','0'.repeat(8388608))).status,413)
  assert.equal((await post('/lab/plan',{})).status,422)
  assert.equal((await post('/lab/not-found',{})).status,404)
  assert.equal((await post('/panel',{},'http://127.0.0.1:15174')).status,403)
  console.log('PASS',cases.length,'Rust comparisons including summon, equipment, axis; origin, size and route guards')
}
const capture=async(p,name)=>{
  await p.evaluate(()=>Promise.all([...document.images].map(i=>i.decode())))
  assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth===innerWidth && document.body.scrollHeight<=innerHeight && [...document.querySelectorAll('dialog')].every(d=>d.scrollWidth<=d.clientWidth)))
  await p.screenshot({path:`reports/live-${name}.png`,animations:'disabled'})
}
async function play(width,height){
  const {p,issues}=await isolated(b,url,width,height)
  const bodies=[]
  p.on('request',r=>{if(r.method()==='POST')bodies.push(r.postDataJSON())})
  await p.goto(url)
  const ready=async()=>{
    await p.waitForFunction(()=>document.querySelectorAll('main img').length===14 && [...document.images].every(i=>i.naturalWidth))
    assert.equal(await p.locator('.demo,.missing').count(),0)
    assert.equal(await p.locator('.connected').textContent(),'本机 Rust · 模型 4')
    assert.equal(await p.locator('.sp strong').innerText(),'3')
  }
  await ready();await capture(p,`battle-${width}`)
  const first=await p.locator('.enemy img').first().elementHandle()
  const action=async selector=>width<=390?p.locator(selector).tap():p.locator(selector).click()
  assert.ok(await p.locator('[data-skill=ult]').isDisabled())
  await p.keyboard.press('q');await p.keyboard.press('1')
  assert.match(await p.locator('.hint').innerText(),/没有可用的终结技/)
  assert.equal(await p.locator('.actions [aria-pressed=true]').count(),0)
  const button=width===320?'[data-skill=skill]':'[data-skill=basic]'
  const target=width===1440?'.enemy:first-child':width===390?'.enemy.center':'.member:nth-child(2)'
  await action(button)
  if(width===1440) await action('.enemy.center')
  await action(target)
  assert.equal(await p.locator(button).getAttribute('aria-pressed'),'true')
  assert.equal(await p.locator(target).getAttribute('aria-pressed'),'true')
  assert.equal(bodies.length,2)
  assert.ok(await first.evaluate(el=>el.isConnected))
  await capture(p,`aim-${width}`)
  const expected=width===1440?'1202:basic:e1':width===390?'1202:basic:e2':'1202:skill:1013'
  if(width===1440){
    await p.keyboard.press('d');await p.locator(target).dblclick()
  } else if(width===320){
    await p.keyboard.press('a');await action(target);await action(target)
  } else await action(button)
  await p.locator('.record').waitFor()
  assert.equal(bodies.length,3)
  assert.deepEqual(bodies.at(-1).lines,[[expected],[]])
  if(width===1440)assert.equal(await p.locator('.damage strong').textContent(),'10,732.59')
  assert.equal(await p.locator('.sp strong').innerText(),width===320?'2':'4')
  assert.ok(await p.locator('[data-skill=basic]').isEnabled())
  await action('.axis');await p.locator('.diff').first().waitFor()
  assert.deepEqual(bodies.at(-1).edit,{mode:'inspect',node:0,index:0})
  await capture(p,`inspect-${width}`);await p.keyboard.press('Escape')
  await action('[data-skill=basic]');await action('[data-skill=basic]')
  await p.locator('.record').filter({hasText:'第 2 步'}).waitFor()
  const upper=[expected,'1002:basic:e1']
  assert.deepEqual(bodies.at(-1).lines,[upper,[]])
  if(width===1440)assert.equal(await p.locator('.damage strong').textContent(),'13,481.09')
  await action('.axis');await p.locator('.diff').first().waitFor()
  assert.equal(bodies.at(-1).edit.index,1)
  await p.getByRole('button',{name:'第 1 步',exact:true}).click();await p.locator('.diff').first().waitFor()
  assert.equal(bodies.at(-1).edit.index,0);await p.keyboard.press('Escape')
  await action('nav button:first-child');await p.locator('dialog .secondary').click()
  await ready();await capture(p,`lower-${width}`)
  await action('[data-skill=basic]');await action('[data-skill=basic]');await p.locator('.record').waitFor()
  assert.deepEqual(bodies.at(-1).lines,[upper,['1206:basic:e1']])
  await p.keyboard.press('r');await p.locator('.diff').first().waitFor()
  assert.equal(bodies.at(-1).edit.node,1);await p.keyboard.press('Escape')
  await p.keyboard.press('t');await p.locator('dialog .secondary').click()
  assert.equal(await p.locator('.record').count(),1)
  assert.deepEqual(issues,{console:[],external:[],failed:[],errors:[]})
  console.log('PASS Rust',width,expected,'both sides + inspect; 0 missing images, external or errors')
  await p.close()
}
async function recover(){
  const {p,issues}=await isolated(b,url,320,700)
  await p.route('**/avatars/*',r=>r.fulfill({contentType:'image/png',body:'broken'}))
  await p.goto(url);await p.locator('.member .missing').first().waitFor()
  await p.keyboard.press('f');await p.keyboard.press('f');await p.locator('.record').waitFor()
  for(const name of ['stale-pin','illegal-step']){
    const body=base.cases.find(c=>c.case===name).body
    await p.route('**/lab/run',r=>r.continue({postData:JSON.stringify(body)}),{times:1})
    await p.getByRole('button',{name:'重新开局'}).click();await p.getByText('确认开局').click()
    await p.locator('[role=alert]').waitFor();assert.match(await p.locator('[role=alert]').innerText(),/422/)
    await p.getByText('返回战场').click();assert.equal(await p.locator('.sp strong').innerText(),'4')
    await p.keyboard.press('r');await p.locator('.diff').first().waitFor();await p.keyboard.press('Escape')
  }
  assert.equal(await p.locator('main img').count(),0)
  assert.deepEqual([...issues.external,...issues.errors,...issues.failed],[])
  assert.ok(issues.console.every(t=>t.includes('422')))
  console.log('PASS bad images fall back to text; both live 422 keep inspectable state',issues.console.length,'expected console errors')
  await p.close()
}
async function keyboardSkills(){
  const {p,issues}=await isolated(b,url,1440,900)
  const lines=[]
  p.on('request',r=>{if(r.url().endsWith('/lab/run') && r.postDataJSON().lines) lines.push(r.postDataJSON().lines)})
  await p.goto(url);await p.locator('[data-skill=skill]:enabled').waitFor()
  const press=async keys=>{for(const key of keys)await p.keyboard.press(key)}
  const swap=async()=>{await press(['t']);await p.locator('dialog .secondary').click()}
  await press(['e','d']);await swap()
  assert.equal(await p.locator('.actions [aria-pressed=true]').count(),0)
  await press(['e','a']);assert.deepEqual(lines,[])
  await press(['e']);await p.locator('.record').waitFor()
  assert.deepEqual(lines,[[[],['1206:skill:e3']]])
  await swap();await press(['e','d']);await p.locator('.member.ally').waitFor()
  await press(['e']);await p.locator('.record').waitFor()
  assert.deepEqual(lines.at(-1),[['1202:skill:1013'],['1206:skill:e3']]);assert.equal(lines.length,2)
  assert.deepEqual(issues,{console:[],external:[],failed:[],errors:[]})
  await p.close();console.log('PASS Rust E/A/D/E ally and enemy, side switch cancels targeting')
}
try {
  await contract()
  for(const [w,h] of [[1440,900],[390,844],[320,700]])await play(w,h)
  await keyboardSkills()
  await recover()
  const {exercise}=await import('./rc.mjs')
  await exercise(b,url)
  const {modelFour}=await import('./model4.mjs')
  await modelFour(b,url)
  const {migration}=await import('./migration.mjs')
  await migration(b,url)
} finally {await b.close();await server.close()}
