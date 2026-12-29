import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {isolated} from './harness.mjs'

export async function modelFour(browser,url){
  for(const [width,height,key] of [[1440,900,'z'],[390,844,'x'],[320,700,'v']]){
    const {p,issues}=await isolated(browser,url,width,height)
    const press=k=>p.keyboard.press(k),loc=s=>p.locator(s)
    const click=name=>p.getByRole('button',{name,exact:true}).click()
    const runs=[]
    p.on('request',r=>{if(r.url().endsWith('/lab/run'))runs.push(r.postDataJSON())})
    const shot=async name=>{
      assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth===innerWidth && document.body.scrollHeight<=innerHeight && [...document.querySelectorAll('dialog,.readout,.guide')].every(d=>d.scrollWidth<=d.clientWidth+1)))
      await p.screenshot({path:`reports/model4-${name}-${width}.png`,animations:'disabled'})
    }
    async function load(data){
      await press('r');await loc('input[type=file]').setInputFiles({name:'replay.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(data))})
      await click('复算并打开回放');await loc('main[aria-busy=false]').waitFor()
    }
    try{
      const ready=p.waitForResponse('**/lab/options');await p.goto(url)
      const response=await ready, options=await response.json()
      assert.deepEqual(response.request().postDataJSON(),{model:4});assert.equal(Object.keys(options.roster).length,101)
      await loc('[data-skill=basic]:enabled').waitFor();await press('c');await loc('[aria-label=查找角色]').fill('饮月')
      await click('技能');await loc('.resolved').first().waitFor();await click('攻略');await loc('.guide .primary').waitFor()
      if(width===1440){
        const search=loc('[aria-label=查找角色]'),ready=loc('.guide .primary')
        const switchActor=async name=>{
          await loc('.artwork img').evaluate(img=>img.decode())
          await search.fill(name)
        }
        await switchActor('卢卡');await loc('.guide').filter({hasText:'暂无该角色的养成或配队方案'}).waitFor()
        assert.equal(await loc('.guide select').count(),0)
        await switchActor('雪衣');await ready.waitFor()
        const branch=p.waitForResponse('**/guides/apply')
        await p.getByLabel('搭配分支').selectOption('1')
        assert.equal((await branch).request().postDataJSON().branch,1);await ready.waitFor()
        await switchActor('火花');await ready.waitFor()
        const option=loc('.guide select').first().locator('option').filter({hasText:'配队 · 火龙'})
        const override=p.waitForResponse('**/guides/apply')
        await loc('.guide select').first().selectOption(await option.getAttribute('value'))
        const request=(await override).request().postDataJSON()
        assert.ok(Number.isInteger(request.team));assert.equal(request.build,undefined);assert.equal(request.branch,0)
        await ready.waitFor();assert.match(await loc('.guide h3').first().innerText(),/主C/)
        await switchActor('饮月');await ready.waitFor();assert.equal(runs.length,1)
      }
      const squad=p.waitForResponse('**/guides/apply');await loc('.guide select').first().selectOption('1')
      assert.equal((await squad).status(),200);await loc('.guide .primary').waitFor();await shot('guide')
      await click('按攻略试穿并预览');await click('预览面板');await loc('[data-stat=atk]').waitFor();assert.equal(runs.length,1)
      await click('应用配装并重新开局');await click('确认应用并开局');await loc('main[aria-busy=false] .member').first().filter({hasText:'饮月'}).waitFor()
      assert.equal(runs.at(-1).worn['1213'].relics.length,6)
      const sample={format:'star-lab-1',request:{pin:options.pin,period:'1037',floor:1,seed:7,goal:'clear',scope:'upper',teams:[[{id:'1213'}]],lines:[[]]}}
      await load(sample);await loc('[data-skill=basic3]').waitFor();assert.equal(await loc('.boosts button').count(),3)
      const kind='basic'+('zxv'.indexOf(key)+1)
      await press(key);await press('d');await shot('boost')
      await press(key);await loc('.record').waitFor();assert.deepEqual(runs.at(-1).lines,[[`1213:${kind}:e2`]])
      if(width===320){
        for(const suffix of ['1-seed7','12-seed7','12-seed7-guide30','12-seed7-guide30-spark']){
          const data=JSON.parse(readFileSync(`../tests-rust/replays/model4-1037-${suffix}.json`,'utf8'))
          const previous=runs.at(-1),before=runs.length
          await load(data)
          if(data.request.pin!==options.pin){
            await loc('[role=alert]').filter({hasText:'回放与当前数据版本不符'}).waitFor();await click('返回战场')
            assert.equal(runs.length,before);assert.deepEqual(runs.at(-1),previous);continue
          }
          assert.deepEqual(runs.at(-1),data.request)
          await press('r');await loc('.diff').first().waitFor()
          const seek=loc('.seek select');assert.equal(+await seek.inputValue(),data.request.lines[0].length-1)
          await seek.selectOption('0');await loc('.diff').first().waitFor();await click('下一步');await loc('.diff').first().waitFor()
          assert.equal(await seek.inputValue(),'1');await press('Escape')
        }
        await shot('replay')
        const steps=runs.at(-1).lines[0].length
        await load({format:'invalid'});await loc('[role=alert]').waitFor();await click('返回战场');assert.ok((await loc('.record').innerText()).includes(`第 ${steps} 步`))
      }
      if(width===1440)for(const n of [3,2,4]){
        await click('重新开局');await loc('.modelSelect select').selectOption(String(n));await click('确认开局')
        await loc('main[aria-busy=false] .connected').filter({hasText:`模型 ${n}`}).waitFor();assert.ok(runs.at(-1).pin.startsWith(n+':'))
      }
      assert.deepEqual(issues,{console:[],external:[],failed:[],errors:[]})
      console.log('PASS model 4',width,kind,'guide → draft → live; replay + actor-specific actions')
    }catch(e){console.error(width,issues,(await loc('body').innerText()).slice(-360));throw e}finally{await p.close()}
  }
}
