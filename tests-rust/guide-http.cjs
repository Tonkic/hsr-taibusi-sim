// Optional live RC.4 provider checks. Only writes to a temporary directory.
const assert=require('node:assert/strict');
const fs=require('node:fs'), path=require('node:path');
const {spawn}=require('node:child_process'), {once}=require('node:events');
const {createInterface}=require('node:readline');
function stock(catalog, members) {
  const items=[], cones=[];
  for(const {id:owner,build,combinations} of members) {
    const sets=Object.entries(combinations[0].sets);
    const slots=sets.filter(([s])=>Number(s)<300).flatMap(([s,n])=>Array(n).fill(s));
    while(slots.length<4)slots.push('102');
    slots.push(...Array(2).fill(sets.find(([s])=>Number(s)>=300)?.[0]??'301'));
    for(const [i,type] of ['HEAD','HAND','BODY','FOOT','NECK','OBJECT'].entries()) {
      const r=Object.values(catalog.relics).find(r=>r.rarity===5&&r.type===type&&r.set_id===slots[i]);
      const prop=build.mains[type]?.[0][0];
      const main=Object.keys(catalog.mains[r.main_affix_id].affixes).find(k=>!prop||prop==='*'||catalog.mains[r.main_affix_id].affixes[k].property===prop);
      assert.ok(main); items.push({owner,item:{id:r.id,level:15,main}});
    }
    const {id,rank}=build.cones[0]; cones.push({owner,item:{id,rank:rank??1}});
  }
  return {items,cones};
}
module.exports=async function(validate) {
  const {STAR_TEST_DATA,STAR_TEST_BIN,STAR_GUIDE_FILE,SystemRoot}=process.env;
  const exe=path.resolve(STAR_TEST_BIN,process.platform==='win32'?'star-server.exe':'star-server');
  const tmp=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'star-guide-'));
  const book=path.join(tmp,'book.json');
  const env={SystemRoot,PATH:'',TEMP:tmp,TMP:tmp,STAR_PORT:'0',STAR_OFFLINE:'1',STAR_GUIDE_FILE:book,STAR_DATA_DIR:path.resolve(STAR_TEST_DATA),HSR_EXPORT_DIR:path.join(tmp,'empty')};
  const child=spawn(exe,[],{env,cwd:tmp,stdio:['ignore','ignore','pipe']});
  const exited=once(child,'exit');
  try {
    const lines=createInterface({input:child.stderr});
    const [first]=await Promise.race([once(lines,'line'),exited]);
    assert.match(first,/^star-server http:\/\/127\.0\.0\.1:\d+ \(replay\)$/);
    const origin=first.split(' ')[1]; let count=0;
    async function post(path,body={},status=200) {
      const r=await fetch(origin+path,{method:'POST',headers:{origin,'content-type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(30000)});
      const response=await r.json();
      const name=path+' '+(body.action||'');
      assert.equal(r.status,status,name+': '+(response.error||r.status));
      validate({case:name,path,status,body,response}); count++;
      return response;
    }
    const list='/guides/list',apply='/guides/apply',combat='/combat/data';
    await post(list,{},503); fs.writeFileSync(book,'{}'); await post(apply,{action:'team',team:38},503);
    fs.copyFileSync(STAR_GUIDE_FILE,book);
    const {release,digest,counts}=await post(list); assert.equal(counts.builds,109);
    const all=await post(combat); assert.equal(all.release,release);
    assert.deepEqual(all.counts,{characters:101,skills:827,traces:2026,eidolons:666});
    assert.equal(all.characters['1407'].max_sp,null);
    assert.ok(all.characters['8008'].resolved['1800701']);
    assert.equal(Object.values(all.skills).filter(s=>!s.params.length).length,131);
    const people=Object.values(all.characters);
    assert.deepEqual([1,2,3,4].map(n=>people.filter(p=>p.coverage.models.includes(n)).length),[14,15,20,101]);
    const mask=await post(combat,{id:'1306',eidolon:6});
    assert.deepEqual(mask.characters['1306'].coverage.missingEidolons,[1,2,4,6]);
    for(const q of [{id:1306},{id:'999999'},{eidolon:7},{eidolon:true},{path:'x'}])await post(combat,q,422);
    await post(list,{url:'x'},422);
    const team={action:'team',team:38,release,digest};
    for(const q of [{...team,digest:'0'.repeat(64)},{...team,release:'1'.repeat(64)},{...team,path:'x'},{...team,choices:[]},{action:'preview',team:38,id:'1213',build:0}]) await post(apply,q,422);
    const members=(await post(apply,team)).members;
    const single={id:'1213',team:38,release,digest};
    const preview=await post(apply,{...single,action:'preview'});
    assert.deepEqual(preview.build,members[0].build);
    const catalog=await post('/catalog');
    const input=stock(catalog,members),raw=input.items.map(e=>e.item);
    await post(apply,{...single,action:'score',items:raw});
    await post(apply,{action:'retain',items:raw});
    await post(apply,{...single,action:'optimize',combination:0,input:{...stock(catalog,[preview]),build:{id:single.id}}});
    const proposal=await post(apply,{...team,action:'allocate',choices:members.map(()=>({combination:0})),input});
    assert.deepEqual(proposal.missingModel3,[]); assert.equal(proposal.missingModel2.length,4);
    const {pin}=await post('/lab/options',{model:3});
    const pool=members.map(m=>m.id), {worn,gold}=proposal.allocation;
    const fight={pin,period:'1037',floor:1,scope:'upper',equipment:'inventory',pool,teams:[pool.map(id=>({id}))],worn,cap:gold,budget:'fast'};
    const plan=await post('/lab/plan',fight); assert.equal(plan.search.verified,true);
    const replay={...fight,lines:plan.lines};
    const {states}=await post('/lab/run',replay); assert.deepEqual(states,plan.states);
    assert.equal(states[0].gold,gold); assert.equal(states[0].spCap,7);
    const index=plan.lines[0].findIndex(cmd=>cmd.startsWith('1213:basic'));
    assert.ok(index>=0); await post('/lab/axis',{...replay,edit:{node:0,index,mode:'inspect'}});
    const dragon={pin,period:'1037',floor:1,scope:'upper',teams:[[{id:'1213'}]],lines:[['1213:basic3:e1']]};
    await post('/lab/run',dragon); await post('/lab/run',{...dragon,pin:(await post('/lab/options')).pin},422);
    const full=await post('/lab/options',{model:4}); assert.equal(Object.keys(full.roster).length,101);
    assert.deepEqual(proposal.missingModel4,[]);
    const group=['1512','1507','1407','1503'];
    const q={pin:full.pin,period:'1037',floor:1,scope:'upper',teams:[group.map(id=>({id}))],budget:'fast'};
    await post('/lab/run',{...q,pin},422);
    // Model 4 before rule revisions shared model 3's archive digest.
    await post('/lab/run',{...q,pin:'4:'+pin.slice(2)},422);
    const p=await post('/lab/plan',q);assert.equal(p.search.verified,true);q.lines=p.lines;q.teams=p.teams;
    const v=await post('/lab/run',q);assert.deepEqual(v.states,p.states);assert.equal(v.states[0].party[2].mechanics.gauge,'新蕊');
    const inspect=await post('/lab/axis',{...q,edit:{node:0,index:q.lines[0].length-1,mode:'inspect'}});
    assert.deepEqual(inspect.after.party.map(a=>a.mechanics),v.states[0].party.map(a=>a.mechanics));
    assert.equal(inspect.after.effectivePunchlines,v.states[0].effectivePunchlines);
    assert.ok(Number.isInteger(v.states[0].effectivePunchlines));
    for(const {mechanics:m} of v.states[0].party){
      assert.equal(typeof m.extraTurn,'boolean');assert.ok(Number.isFinite(m.elation));
      assert.ok(Number.isInteger(m.effectiveApplause));
    }
    const wish={pin:full.pin,period:'1037',floor:12,scope:'upper',teams:[[{id:'1511'},{id:'1002'}]],lines:[['1511:skill:1002']]};
    await post('/lab/run',{...wish,lines:[['1511:skill:1511']]},422);
    const afterWish=(await post('/lab/run',wish)).states[0];
    const checkWish=await post('/lab/axis',{...wish,edit:{node:0,index:0,mode:'inspect'}});
    assert.ok(!checkWish.choices.some(c=>c.command==='1511:skill:1511'));
    assert.equal(afterWish.debtLoss,0);assert.equal(checkWish.after.debtLoss,0);
    assert.ok(afterWish.enemies.length && afterWish.enemies.some(e=>e.elationDebt>0));
    for(const [k,e] of afterWish.enemies.entries()) {
      assert.equal(e.elationDebt,checkWish.after.enemies[k].elationDebt);
      assert.equal(e.availableHpCap,checkWish.after.enemies[k].availableHpCap);
      assert.ok(Math.abs(e.elationDebt+e.availableHpCap-e.maximum)<0.011);
    }
    const fixture=tag=>JSON.parse(fs.readFileSync(path.join(__dirname,`replays/model4-1037-12-seed7-guide30-combat${tag}.json`),'utf8')).request;
    await post('/lab/run',fixture('3'),422);
    await post('/lab/run',fixture('7'),422);
    const hard=fixture('8');assert.equal(hard.pin,full.pin);
    const pair=(await post('/lab/run',hard)).states;
    for(const [node,t] of pair.entries()) {
      assert.equal(t.spCap,node?5:8);assert.equal(t.outcome,'win');
      assert.ok(Math.abs(t.damage-t.party.reduce((n,a)=>n+a.damage,0))<0.03);
      const net=t.damage-t.summonDamage+t.recoilLoss+t.debtLoss-t.summonDebtLoss-t.enemyHeal;
      assert.ok(Math.abs(net-(node?39790022:28012931))<0.021);
    }
    const at=(node,index)=>post('/lab/axis',{...hard,edit:{mode:'inspect',node,index}});
    const loot=pair[0].party[0].mechanics.loot;
    assert.deepEqual(loot,{fixed:27,paid:7,sword:12,bomb:13,beans:9,chance:0});
    const selfUlts=pair[0].log.filter(e=>e.actor==='1506'&&e.kind==='ult');
    assert.equal(selfUlts.length,3);for(const e of selfUlts)assert.deepEqual(e.targets,['1506']);
    const short=fixture('8-short');
    const firstBasic=short.lines[0].findIndex(cmd=>cmd.startsWith('1506:basic:'));
    const hit=await post('/lab/axis',{...short,edit:{mode:'inspect',node:0,index:firstBasic}});
    const [pre,afterHit]=[hit.before,hit.after].map(t=>t.party[0].mechanics);
    assert.deepEqual([pre.galaxyBasicsNeeded,afterHit.galaxyBasicsNeeded],[3,2]);
    assert.deepEqual([pre.loot.chance,afterHit.loot.chance],[1,1]);
    assert.equal(afterHit.loot.fixed-pre.loot.fixed,3);
    assert.equal(afterHit.loot.paid,pre.loot.paid);
    const split=hard.lines[0].findIndex(x=>x.startsWith('rival:'));assert.ok(split>0);
    const selection=await at(0,split);
    assert.equal(selection.choices.length,4);assert.ok(selection.choices.every(x=>x.command.startsWith('rival:')));
    assert.equal(selection.before.sp,selection.after.sp);assert.equal(selection.before.av,selection.after.av);
    const prefix=hard.lines[0].slice(0,split);
    await post('/lab/run',{...hard,lines:[[...prefix,'wait'],[]]},422);
    const nest=(await post('/lab/run',{...hard,lines:[prefix,[]]})).states[0];
    assert.deepEqual(nest.choices,selection.choices.map(x=>x.command));
    const owner=nest.enemies.find(e=>e.encounter?.choosing);assert.equal(owner.id,3024030);
    assert.equal(nest.enemies.filter(e=>e.id===8022012&&e.summoner===owner.key).length,4);
    assert.equal(selection.after.enemies.find(e=>e.key===owner.key).encounter.rival,'1506');
    assert.ok((await at(0,0)).before.enemies.some(e=>e.encounter?.rehearsal));
    const archers=(await at(0,2)).after.enemies.filter(e=>e.summoner);
    assert.equal(archers.length,2);assert.ok(archers.every(e=>e.encounter.speed===0));
    const boss=(await at(1,35)).after;assert.ok(boss.strife);assert.equal(boss.enemies.filter(e=>e.captive).length,4);
    const extra=hard.lines[0].findIndex(x=>x.startsWith('1503:ult:'));assert.ok(extra>=0);
    const bonus=await at(0,extra+1);assert.ok(bonus.before.party.some(a=>a.mechanics.extraTurn));
    assert.ok(!bonus.choices.some(x=>x.command.includes(':ult:')));
    fs.appendFileSync(book,' '); await post(list,{},503); await post(apply,team,503);
    console.log(`${count} live HTTP checks: guide actions, model 3/4 plan + replay + inspect, ${gold} gold, ${index+1} first Dragon step`);
  } finally {
    child.kill(); await exited; fs.rmSync(tmp,{recursive:true,force:true});
  }
};
