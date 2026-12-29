import assert from 'node:assert/strict'
import { mkdirSync, readFileSync } from 'node:fs'
import { createServer } from 'vite'
import { browser, isolated, production } from './harness.mjs'

const b=await browser()
const components=process.argv[2]==='components'
const custom=process.env.LAB_MOCK_URL
const dev=custom ? null : await createServer({mode:'mock',server:{port:15174,strictPort:true,hmr:false,open:false},logLevel:'error'})
await dev?.listen()
const url=custom || dev.resolvedUrls.local[0]
const shot=async (p,name)=>{
  await p.evaluate(()=>Promise.all(document.getAnimations().map(a=>a.finished)))
  await p.screenshot({path:`reports/${name}.png`,animations:'disabled'})
}
const visible=async(p,selector)=>p.locator(selector).first().waitFor()
const clean=issues=>assert.deepEqual(issues,{console:[],external:[],failed:[],errors:[]})
const fits=async p=>{
  const layout=await p.evaluate(()=>({width:innerWidth,height:innerHeight,bodyWidth:document.documentElement.scrollWidth,
    bodyHeight:document.documentElement.scrollHeight,overflow:[...document.querySelectorAll('dialog')].some(el=>el.scrollWidth>el.clientWidth),
    buttons:[...document.querySelectorAll('.actions button,.axis')].every(el=>el.getBoundingClientRect().bottom<=innerHeight)}))
  assert.equal(layout.width,layout.bodyWidth,JSON.stringify(layout))
  assert.ok(layout.bodyHeight<=layout.height && layout.buttons && !layout.overflow,JSON.stringify(layout))
}
async function opening(p) {
  await visible(p,'[data-skill=basic]:enabled')
  assert.equal(await p.locator('.actions button').count(),3)
  assert.equal(await p.getByText('确认出手').count(),0)
  assert.equal(await p.locator('.sp strong').innerText(),'3')
  assert.equal(await p.locator('.active .identity').innerText(),'停云')
  assert.match(await p.locator('.enemy[aria-pressed=true]').innerText(),/E1/)
}
async function stepped(p) {
  await visible(p,'.record')
  assert.equal(await p.locator('.sp strong').innerText(),'4')
  assert.equal(await p.locator('.active .identity').innerText(),'丹恒')
  assert.equal(await p.locator('.damage strong').innerText(),'12,345.67')
}
async function dialogs() {
  const {p,issues}=await isolated(b,url,390,844)
  await p.emulateMedia({reducedMotion:'reduce'})
  await p.goto(url);await opening(p)
  await p.locator('.axis').click();await visible(p,'dialog')
  assert.match(await p.locator('dialog').innerText(),/还没有行动/)
  await p.keyboard.press('Escape')
  assert.equal(await p.evaluate(()=>document.activeElement.className),'axis')
  await p.getByRole('button',{name:'默认阵容'}).click()
  await p.locator('.lineup button').first().click();await visible(p,'.character .readout')
  assert.equal(await p.locator('dialog[open]').count(),2)
  await p.keyboard.press('Escape');await visible(p,'.lineup');await p.keyboard.press('Escape')
  await p.keyboard.press('?');await visible(p,'dialog');await p.keyboard.press('d');await p.keyboard.press('f')
  await p.keyboard.press('Escape');await opening(p)
  await p.evaluate(()=>{
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'d',isComposing:true}))
    for(const opt of [{repeat:true},{ctrlKey:true},{metaKey:true},{shiftKey:true},{altKey:true},{isComposing:true}])
      window.dispatchEvent(new KeyboardEvent('keydown',{key:'f',...opt}))
    const input=document.createElement('input');document.body.append(input);input.focus()
    input.dispatchEvent(new KeyboardEvent('keydown',{key:'d',bubbles:true}));input.remove()
  })
  await opening(p)
  assert.equal(await p.locator('.actions [aria-pressed=true]').count(),0)
  await p.keyboard.press('e');assert.ok(await p.locator('.enemy').first().isDisabled())
  await p.keyboard.press('d');assert.match(await p.locator('.member.ally').innerText(),/黑塔/)
  await p.keyboard.press('Escape');await opening(p)
  await p.keyboard.press('Space');await opening(p)
  for(const key of ['f','d','Escape','e','d','Escape']) await p.keyboard.press(key)
  assert.equal(await p.locator('.enemy.center').getAttribute('aria-pressed'),'true')
  await p.keyboard.press('a');await opening(p)
  await p.keyboard.press('q');await opening(p)
  assert.match(await p.locator('.hint').innerText(),/没有可用的终结技/)
  assert.ok(await p.locator('[data-skill=ult]').isDisabled())
  await p.keyboard.press('Escape');await p.keyboard.press('Enter');await opening(p)
  assert.equal(await p.evaluate(()=>document.getAnimations().length),0)
  await p.keyboard.press('c');await visible(p,'.character .readout');await p.locator('.artwork img').evaluate(img=>img.decode());await shot(p,'party-direction')
  await p.keyboard.press('Escape');await p.keyboard.press('f');await p.keyboard.press('f');await stepped(p)
  clean(issues);await p.close();console.log('PASS Sheet stack, focus, empty, reduced motion, IME, ally targeting',issues)
}
async function battle(width,height) {
  const {p,issues}=await isolated(b,url,width,height)
  const tap=async selector=>width<=500?p.locator(selector).tap():p.locator(selector).click()
  await p.goto(url);await opening(p);await fits(p)
  if (![1440,390,320].includes(width)) {clean(issues);await p.close();console.log('PASS layout',width);return}
  await shot(p,`battle-${width}`)
  await p.keyboard.press('f');await visible(p,'[data-skill=basic][aria-pressed=true]')
  await p.keyboard.press('t');await p.getByText('使用默认阵容开局').click();await p.getByText('确认开局').click();await opening(p)
  assert.equal(await p.locator('.actions [aria-pressed=true]').count(),0)
  await p.locator('.enemy').first().dblclick();await opening(p)
  const first=await p.locator('.piece').first().elementHandle()
  if(width===1440) await p.keyboard.press('d');else await tap('.enemy.center')
  await visible(p,'.enemy.center[aria-pressed=true]')
  assert.match(await p.locator('.hint').innerText(),/暂无样例/)
  assert.equal(await first.evaluate(node=>node.isConnected),true)
  if(width===1440){await p.keyboard.press('a');await p.keyboard.press('f');await opening(p);await p.keyboard.press('f')}
  else {
    await tap('[data-skill=basic]');await tap('.enemy:first-child');await opening(p)
    await tap(width===390?'.enemy:first-child':'[data-skill=basic]')
  }
  await stepped(p);await fits(p)
  assert.ok(await p.locator('[data-skill=basic]').isEnabled())
  assert.match(await p.locator('.hint').innerText(),/暂无样例/)
  if(width===1440)await p.keyboard.press('r');else await tap('.record')
  await visible(p,'.diff');await fits(p)
  const text=await p.locator('dialog').innerText()
  assert.match(text,/战技点\s*3\s*→\s*4/);assert.match(text,/黑塔 · 追加攻击/)
  await shot(p,`inspect-${width}`)
  await p.keyboard.press('Escape');await stepped(p)
  for(const [key,reason] of [['过期 pin','数据已变'],['非法 wait','不合法']]){
    await tap('.demo');await p.getByText('模拟'+key).click();await visible(p,'[role=alert]')
    assert.match(await p.locator('[role=alert]').innerText(),new RegExp('422.*'+reason))
    await p.getByText('返回战场').click();await stepped(p)
  }
  await tap('.axis');await visible(p,'.diff');await p.keyboard.press('Escape');await stepped(p)
  clean(issues);await p.close();console.log('PASS G1',width,height,issues)
}
async function http() {
  const service=await production()
  try {
    const {p,issues}=await isolated(b,service.url,1440,900)
    const {control}=service
    control.refuse=true;await p.goto(service.url);await visible(p,'[role=alert]')
    assert.match(await p.locator('[role=alert]').innerText(),/503/)
    assert.equal(await p.locator('.enemy,.demo').count(),0)
    control.refuse=false;await p.getByText('重新连接').click();await opening(p)
    control.delay=180
    await p.locator('[data-skill=basic]').click()
    await p.locator('.enemy').first().click()
    assert.equal(await p.locator('[data-skill=basic]').getAttribute('aria-pressed'),'true')
    assert.deepEqual(control.requests,['options','options','opening'])
    await p.locator('[data-skill=basic]').evaluate(el=>{el.click();el.click();el.click()});await stepped(p)
    assert.deepEqual(control.requests,['options','options','opening','step'])
    const start=p.waitForRequest('**/lab/axis')
    await p.keyboard.press('r');await start;await p.keyboard.press('Escape')
    await p.keyboard.press('c');await visible(p,'.bio')
    await new Promise(resolve=>setTimeout(resolve,300))
    assert.equal(await p.locator('dialog').count(),1);await visible(p,'.bio')
    await p.keyboard.press('Escape');await p.keyboard.press('r');await visible(p,'.diff')
    await p.keyboard.press('Escape');await stepped(p)
    assert.deepEqual(control.requests.slice(4),['inspect','inspect'])
    assert.ok(issues.console.every(t=>t.includes('503')) && issues.failed.every(path=>path==='/lab/axis'))
    assert.deepEqual([...issues.errors,...issues.external],[])
    console.log('PASS dist with fixture HTTP; intentional 503 + closed read',issues)
    await p.close()
  } finally {service.close()}
}
async function ultimates() {
  // Isolate synthetic choices to this page. Capture outgoing lines, never fabricate a battle result.
  const service=await production()
  try {
    const {p,issues}=await isolated(b,service.url,320,700)
    const cases=JSON.parse(readFileSync('../contracts/v1/examples/demo.json','utf8')).cases
    const opening=cases.find(c=>c.case==='opening').response
    opening.stage.goal='clear'
    opening.result.rule='击败全部目标 · 合计 ≤ 29 轮'
    opening.states[0].choices.push('1105:ult:*','1202:ult:1002','1202:ult:1013','1002:ult:e1','1002:ult:e3')
    const sent=[]
    await p.route('**/lab/run',route=>{
      const {lines}=route.request().postDataJSON()
      if(!lines) return route.fulfill({json:opening})
      sent.push(lines)
      return route.fulfill({status:422,json:{error:'测试仅捕获指令'}})
    })
    const keys=async (...list)=>{for(const k of list) await p.keyboard.press(k)}
    const check=async command=>{
      await visible(p,'[role=alert]')
      assert.deepEqual(sent.splice(0),[[[command],[]]])
      await p.getByText('返回战场').click()
      assert.equal(await p.locator('.actions [aria-pressed=true]').count(),0)
    }
    await p.goto(service.url);await visible(p,'.ultimates button');await fits(p)
    assert.equal(await p.locator('.ultimates button').count(),3)
    await keys('2');assert.match(await p.locator('.hint').innerText(),/没有可用/)
    await keys('q','d');assert.match(await p.locator('.member.ally').innerText(),/黑塔/)
    assert.deepEqual(sent,[]);await keys('q');await check('1202:ult:1013')
    await keys('3','1','d');assert.equal(await p.locator('.who b').innerText(),'丹恒')
    assert.equal(await p.locator('.enemy.center').isDisabled(),true)
    await keys('q');await check('1002:ult:e3')
    await keys('4','d');assert.match(await p.locator('.who').innerText(),/全体/);await fits(p)
    await keys('4');await check('1105:ult:*')
    await p.locator('.ultimates button').first().tap();await p.locator('.enemy').first().dblclick()
    await check('1002:ult:e1')
    assert.ok(issues.console.every(t=>t.includes('422')))
    assert.deepEqual([...issues.external,...issues.errors,...issues.failed],[])
    await p.close();console.log('PASS synthetic ult Q and slots 1–4, ally, enemy, all, expected capture-only 422')
  } finally { service.close() }
}
try {
  mkdirSync('reports',{recursive:true})
  if(components) {await dialogs();await ultimates()}
  else {
    for(const [w,h] of [[1440,900],[390,844],[320,700],[768,880],[921,768],[1024,768],[740,900]])await battle(w,h)
    await http()
  }
} finally {await b.close();await dev?.close()}
