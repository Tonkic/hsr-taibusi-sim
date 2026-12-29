import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {isolated} from './harness.mjs'

export async function migration(b,url){
  for(const [width,height] of [[1440,900],[390,844],[320,700]]){
    const {p,issues}=await isolated(b,url,width,height)
    const loc=s=>p.locator(s),key=k=>p.keyboard.press(k),button=name=>p.getByRole('button',{name,exact:true}),click=name=>button(name).click()
    const wait=()=>loc('main[aria-busy=false]').waitFor()
    const calls=async(path,action)=>{
      const [r]=await Promise.all([p.waitForResponse('**'+path,{timeout:60000}),action()])
      const data=await r.json();assert.equal(r.status(),200,`${path}: ${data.error}`);return data
    }
    const shot=async name=>{
      const overflow=await p.evaluate(()=>[document.documentElement,...document.querySelectorAll('dialog[open],.lab,.lab fieldset,footer')].filter(d=>d.scrollWidth>d.clientWidth+1).map(d=>[d.className,d.scrollWidth,d.clientWidth]))
      assert.deepEqual(overflow,[],name+JSON.stringify(overflow))
      await p.screenshot({path:`reports/migration-${name}-${width}.png`,animations:'disabled'})
    }
    const requests=[]
    p.on('request',r=>{if(r.method()==='POST')requests.push([new URL(r.url()).pathname,r.postDataJSON()])})
    const last=path=>requests.filter(([k])=>k===path).at(-1)[1]
    try{
      await p.goto(url);await wait();await shot('battle')
      await key('f');await key('f');await loc('.record').waitFor()
      await loc('.planLink').click();await loc('.planner select').last().selectOption('item');await shot('setup')
      const plan=await calls('/lab/plan',()=>click('开始搜轴'));await loc('.planner .verdict').waitFor()
      assert.deepEqual(last('/lab/plan').lines,[['1202:basic:e1'],[]]);assert.ok(plan.search.verified)
      assert.equal(requests.filter(([k])=>k==='/lab/run').length,2);await shot('plan')
      const download=p.waitForEvent('download');await click('导出候选回放');const f=await download
      const file=JSON.parse(readFileSync(await f.path(),'utf8'));assert.equal(file.format,'star-lab-1');assert.deepEqual(file.request.lines,plan.lines)
      await calls('/lab/run',()=>click('采纳并复算'));await wait();assert.deepEqual(last('/lab/run').lines,plan.lines)
      await key('r');await loc('.diff').first().waitFor();await loc('.seek select').selectOption('0');await loc('.editAxis summary').click()
      const edit=await calls('/lab/axis',()=>click('预览改轴'));await loc('.editAxis .verdict').waitFor();await shot('edit')
      assert.deepEqual(edit.lines[1],plan.lines[1]);assert.notEqual(edit.lines[0][0],plan.lines[0][0]);assert.ok(edit.firstChanged===1)
      await calls('/lab/run',()=>click('采纳改轴并复算'));await wait();assert.deepEqual(last('/lab/run').lines,edit.lines)
      await key('r');await loc('.diff').first().waitFor();await calls('/lab/run',()=>click('撤销上次采纳'));await wait();assert.deepEqual(last('/lab/run').lines,plan.lines)
      await key('r');await loc('.diff').first().waitFor();await loc('[aria-label="选择回放 JSON"]').setInputFiles(await f.path());await calls('/lab/run',()=>click('复算并打开回放'));await wait();assert.deepEqual(last('/lab/run'),file.request)
      await key('r');await loc('.diff').first().waitFor();await p.getByLabel('筛选行动',{exact:true}).selectOption('ult')
      assert.equal(await loc('.tabs button').count(),plan.lines[0].filter(c=>c.includes(':ult:')).length)
      await calls('/lab/run',()=>click('播放本队'));await p.waitForFunction(()=>+document.querySelector('.player input')?.value>=1);await click('暂停');await shot('play')
      await click('回放倍速');await click('回放倍速');await calls('/lab/run',()=>click('回到开局'));await p.waitForFunction(()=>document.querySelector('.player input').value==='0')
      await key('f');await key('d');await calls('/lab/run',()=>key('f'));await wait();assert.deepEqual(last('/lab/run').lines,[['1202:basic:e2'],plan.lines[1]])
      await key('r');await loc('.diff').first().waitFor();await calls('/lab/run',()=>click('撤销上次采纳'));await wait();assert.deepEqual(last('/lab/run').lines,[[],plan.lines[1]])
      await key('r');await loc('.diff').first().waitFor();const complete=p.waitForEvent('download');await click('导出完整回放');assert.deepEqual(JSON.parse(readFileSync(await (await complete).path(),'utf8')).request.lines,plan.lines)
      await click('全轴结算');await click('关闭播放栏')
      await key('p');await loc('.planner select').first().selectOption('auto');await loc('.planner select').nth(2).selectOption('fast')
      const auto=await calls('/lab/plan',()=>click('开始搜轴'));assert.ok(auto.search.verified&&auto.search.auto);await loc('.planner .verdict').waitFor();await key('Escape')
      await key('b');await loc('.backpack input[type=file]').setInputFiles('../examples/inventory.synthetic.json');const imported=await calls('/inventory',()=>click('预览库存'));await click('确认使用')
      await calls('/score',()=>click('计算评分'));await loc('.stockList strong').first().waitFor();await shot('inventory')
      await calls('/guides/apply',()=>click('攻略留存建议'))
      await p.getByText('评分权重与离线攻略',{exact:true}).click();await p.getByLabel('养成方案').selectOption('0');const scored=await calls('/guides/apply',()=>click('计算评分'));assert.equal(scored.scoring.pieces.length,imported.relics.length);await p.getByLabel('养成方案').selectOption('-1')
      await click('手动试装');await p.getByLabel('头部',{exact:true}).selectOption('-2');await calls('/panel',()=>click('预览穿戴面板'));assert.equal(last('/panel').relics.length,5)
      await click('带入单靶演练');const duo=await calls('/duo',()=>click('应用试装 1002（留空用双人预设）'));await calls('/run',()=>click('运行单靶'))
      assert.equal(last('/run').team[0].relics.length,5);assert.deepEqual(last('/run').team[1],duo.team[1]);assert.deepEqual(last('/run').team[0].rotation,duo.team[0].rotation);await key('Escape')
      await click('自动配装');await calls('/optimize',()=>click('搜索配装'));await button('试穿此方案').first().click();await button('确认配装并开局').waitFor();await shot('optimize')
      await calls('/lab/run',()=>click('确认配装并开局'));await wait();assert.equal(last('/lab/run').worn['1002'].relics[0].subs[0].display,.09)
      await key('b');await loc('.backpack>details summary').click()
      const cones=JSON.parse(readFileSync('../examples/inventory.synthetic.json','utf8')).light_cones.map(({location,...v})=>v)
      await loc('.backpack input[type=file]').setInputFiles({name:'cones.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({light_cones:cones}))})
      const raw=await calls('/inventory',()=>click('预览库存'));assert.equal(raw.cones_only,true);await click('确认使用');await loc('.backpack .brief').filter({hasText:'3 名角色'}).filter({hasText:`遗器 ${imported.relics.length}`}).waitFor()
      if(!await button('使用本场装备副本').isVisible())await loc('.backpack>details summary').click()
      await click('使用本场装备副本');await click('确认使用');await click('跨队分配')
      await p.getByText('攻略整队分配',{exact:true}).click();await click('读取攻略方案');const guide=await calls('/guides/apply',()=>click('预览攻略队伍'));assert.equal(guide.members.length,4);await button('按攻略独占分配').waitFor()
      const alloc=await calls('/lab/allocate',()=>click('计算跨队分配'));assert.equal(alloc.ids.length,8)
      await p.getByLabel('逐档预算').selectOption('fast');const trial=await calls('/lab/plan',()=>click('从低金逐档搜轴'));assert.ok(trial.search.verified);assert.deepEqual(last('/lab/plan').lines,[[],[]]);await loc('details[open]>summary').filter({hasText:'优选 ·'}).waitFor({timeout:60000});await shot('tier')
      await button('核对并预览分配').first().click();await button('确认配装并开局').waitFor();await shot('allocate')
      await calls('/lab/run',()=>click('确认配装并开局'));await wait();assert.equal(last('/lab/run').pool.length,8)
      await key('m');await loc('form select').nth(1).selectOption('12');await p.getByLabel('推演范围').selectOption('triple')
      await calls('/lab/run',()=>click('按此设置重新开局'));await wait();assert.equal(last('/lab/run').teams.length,3)
      await key('t');await click('切换至第三队');await loc('.stage').filter({hasText:'第三队'}).waitFor()
      await key('m');await p.getByLabel('推演范围').selectOption('single');await p.getByLabel('敌方目标').selectOption('0')
      await calls('/lab/run',()=>click('按此设置重新开局'));await wait();assert.equal(await loc('.enemy').count(),1)
      await key('t');await click('手动编队');await loc('.lineupEdit select').first().selectOption('example');await shot('lineup')
      await loc('.lineupEdit .stripline button').nth(1).click();await calls('/lab/run',()=>click('确认编队并开局'));await wait();assert.equal(await loc('.member').count(),3)
      await click('更多工具');await p.getByText('单靶演练与经典回放',{exact:true}).click();await p.getByLabel('单靶文件').setInputFiles('../examples/duo.json')
      await calls('/run',()=>click('运行单靶'));await click('上一帧');await shot('classic');await p.getByText('数据中心 · 版本与更新',{exact:true}).click();await calls('/data/status',()=>click('读取本机数据状态'));await button('联网检查更新').waitFor()
      await calls('/duo',()=>click('载入双人预设'));await calls('/multihit',()=>click('载入多段预设'));await calls('/run',()=>click('运行单靶'));assert.equal(last('/run').seed,15)
      await p.getByText('交互推演示例',{exact:true}).click();await calls('/lab/run',()=>click('打开满星示例'));await wait();assert.equal(last('/lab/run').pin[0],'1');await loc('.record').waitFor()
      assert.ok(requests.every(([k])=>!k.startsWith('/data/')||k==='/data/status'))
      assert.deepEqual(issues,{console:[],external:[],failed:[],errors:[]})
      console.log('PASS migration',width,plan.lines.map(l=>l.length),auto.result.passed,edit.conflict,'stock, allocation, scopes, classic')
    }catch(e){console.error(width,issues,(await loc('body').innerText()).slice(-480));throw e}finally{await p.close()}
  }
}
