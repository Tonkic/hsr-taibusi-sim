import assert from 'node:assert/strict'
import {isolated} from './harness.mjs'

async function verify(b,url,width,height){
  const {p,issues}=await isolated(b,url,width,height)
  const loc=selector=>p.locator(selector), press=key=>p.keyboard.press(key)
  const click=name=>p.getByRole('button',{name,exact:true}).click()
  const runs=[]
  p.on('request',r=>{if(r.url().endsWith('/lab/run'))runs.push(r.postDataJSON())})
  const capture=async name=>{
    assert.ok(await p.evaluate(()=>document.documentElement.scrollWidth===innerWidth && document.body.scrollHeight<=innerHeight && [...document.querySelectorAll('dialog')].every(d=>d.scrollWidth<=d.clientWidth+1)))
    await p.screenshot({path:`reports/rc-${name}-${width}.png`,animations:'disabled'})
  }
  try{
    const initial=p.waitForResponse('**/lab/run')
    await p.goto(url);await loc('[data-skill=basic]:enabled').waitFor()
    const before=(await (await initial).json()).states[0].party[2]
    const cast=async(key,n)=>{
      await press(key);if(key!=='w')await press(key)
      await loc('.record').filter({hasText:`第 ${n} 步`}).waitFor()
    }
    for(let n=1;n<=4;n++)await cast('f',n)
    await loc('[data-skill=wait]').waitFor();await capture('ult')
    await cast(width===390?'w':'1',5)
    assert.equal(runs.at(-1).lines[0][4],width===390?'wait':'1002:ult:e2')
    if(width===1440){
      for(let n=6;n<=50;n++){
        const button=loc('.ultimates button').first()
        await cast(await button.count()?(await button.getAttribute('aria-label'))[0]:'f',n)
      }
      assert.equal(await loc('.actions button:enabled').count(),0)
      assert.match(await loc('.who').innerText(),/胜利/)
      await press('r');await loc('.diff').first().waitFor();assert.equal(await loc('.tabs button').count(),50)
      await click('第 5 步');await loc('.diff').first().waitFor();await capture('axis');await press('Escape')
    }
    await loc('.member').nth(2).click();await loc('.rail').getByText('遗器').click();await loc('[data-slot=HEAD]').click()
    if(width===1440){
      await loc('[aria-label=搜索遗器]').fill('司铎');await click('增加暴击率命中次数');await click('更换试穿')
    }else{
      await click('自定义词条');await click('减少暴击率命中次数');await click('更新试穿')
    }
    await click('返回遗器总览')
    await loc('.configure').click()
    const selects=loc('.workshop select')
    await selects.nth(0).selectOption('2');await selects.nth(1).selectOption('20003')
    await selects.nth(2).selectOption('40');await selects.nth(3).selectOption('3')
    const panelResponse=p.waitForResponse('**/panel')
    await click('预览面板');const panel=await (await panelResponse).json()
    await loc('[data-stat=atk]').waitFor();await capture('build')
    assert.equal(panel.id,'1202');assert.equal(runs.length,width===1440?51:6)
    await click('应用配装并重新开局');await press('Escape');await loc('[data-stat=atk]').waitFor()
    if(width===320){
      for(const status of [409,503]){
        await p.route('**/lab/run',r=>r.fulfill({status,json:{error:'注入失败'}}),{times:1})
        await click('应用配装并重新开局');await click('确认应用并开局');await loc('[role=alert]').waitFor()
        assert.match(await loc('[role=alert]').innerText(),new RegExp(String(status)))
        await click('返回战场');assert.match(await loc('.record').innerText(),/第 5 步/)
        await loc('.member').nth(2).click();await loc('.configure').click();assert.equal(await selects.nth(1).inputValue(),'20003')
      }
    }
    await click('应用配装并重新开局');const opening=p.waitForResponse('**/lab/run');await click('确认应用并开局')
    const result=await (await opening).json();assert.ok(result.states,JSON.stringify(result.error))
    await loc('main[aria-busy=false] .empty').waitFor()
    const body=runs.at(-1),spec=body.worn['1202'],after=result.states[0].party[2]
    assert.equal(body.pool.length,8);assert.equal(body.lines,undefined);assert.equal(spec.eidolon,2)
    assert.deepEqual(spec.cone,{id:'20003',rank:3,level:40});assert.equal(after.atk,panel.atk)
    assert.notEqual(panel.atk,before.atk)
    assert.equal(spec.relics[0].id,width===1440?'61211':'61021');assert.equal(spec.relics[0].level,15)
    assert.equal(spec.relics[0].subs[0].count,width===1440?3:1)
    assert.equal(result.states[0].active,width===1440?'1002':'1202')
    await cast('f',1);const damage=await loc('.damage strong').innerText()
    assert.equal(runs.at(-1).lines[0][0],result.states[0].active+':basic:e1');assert.notEqual(damage,'10,732.59')
    assert.deepEqual(runs.at(-1).worn,body.worn);await cast('f',2);await press('r');await loc('.diff').first().waitFor();await press('Escape')
    if(width===1440){
      await press('c');await loc('[aria-label=查找角色]').fill('姬子');await loc('.configure').click()
      await selects.first().selectOption('1');await click('应用配装并重新开局');await click('确认应用并开局')
      await loc('main[aria-busy=false] .empty').waitFor();assert.match(await loc('.member').nth(1).innerText(),/姬子/)
      assert.deepEqual(runs.at(-1).worn['1202'],spec);assert.equal(runs.at(-1).worn['1003'].cone,null)
      await press('m');await loc('form select').first().selectOption('2028')
      await loc('form select').nth(1).selectOption('2');await loc('form select').last().selectOption('stars')
      await loc('form input').fill('9');await click('按此设置重新开局')
      await loc('main[aria-busy=false] .stage').filter({hasText:'第 2 层'}).waitFor()
      const next=runs.at(-1);assert.deepEqual([next.period,next.floor,next.seed,next.goal],['2028',2,9,'stars'])
      assert.deepEqual(next.worn['1202'],spec)
    }
    assert.deepEqual([...issues.failed,...issues.external,...issues.errors],[])
    assert.ok(issues.console.every(t=>width===320&&/409|503/.test(t)))
    console.log('PASS RC',width,'panel ATK',panel.atk,'first damage',damage,'axis, ultimate/wait, equipment & restart')
  }catch(e){console.error(width,issues,(await loc('body').innerText()).slice(-550));throw e}
  finally{await p.close()}
}
export async function exercise(b,url){for(const [w,h] of [[1440,900],[390,844],[320,700]])await verify(b,url,w,h)}
