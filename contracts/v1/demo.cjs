// Public UI fixture. All combat stats, enemies and outcomes below are invented.
// Share the request identifiers with the contract suite, never load a player export.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { pin } = require('./examples/additional.json');
const defaults = [['1002','1013','1202','1105'],['1206','1103','1106','1110']];
const profiles = {
  1002:['丹恒','Wind'], 1013:['黑塔','Ice'], 1202:['停云','Thunder'], 1105:['娜塔莎','Physical'],
  1206:['素裳','Physical'], 1103:['希露瓦','Thunder'], 1106:['佩拉','Ice'], 1110:['玲可','Quantum']
};
function unit(id, variant) {
  const [name,element] = profiles[id];
  const role = ({1013:'群攻',1202:'辅助',1105:'治疗',1103:'群攻',1106:'辅助',1110:'治疗'})[id] ?? '输出';
  // Reuse templates, not physical items: every member owns a distinct copy.
  const cone = {id:'99001',level:1,rank:1};
  const relics = Array.from({length:6},(_,i)=>({id:`9900${i+1}`,level:0,main:1,subs:[]}));
  return {id,name,element,role,coverage:{levels:{basic:1,skill:1,ult:1,talent:1},sets:[],cone:'',missing:[]},
    eidolon:0,cone:'演练光锥',coneId:cone.id,rank:cone.rank,gold:0,characterGold:0,coneGold:0,
    loadout:{cone,relics},relics:relics.length,source:'合成',hp:3000,def:800,energy_cap:120,warnings:[],
    atk:1500+variant*150,spd:id==='1202'||id==='1206'?140:110,crit_rate:0.5,crit_dmg:1};
}
const roster = Object.fromEntries(Object.keys(profiles).map(id=>[id,[unit(id,0),unit(id,1)]]));
const period = {id:'1037',name:'太卜司演练',mode:'maze',start:null,end:null,live:false,floors:[1],starFloors:[]};
const options = {pin,legacyPin:'1'+pin.slice(1),version:'taibusi-demo',periods:[period],defaults,
  starTeams:[...defaults,[]],modes:{maze:'混沌',story:'虚构',boss:'末日'},blessings:{},roster};
const opening = {pin,period:period.id,floor:1,goal:'zero',seed:7,teams:defaults.map(t=>t.map(id=>({id})))};
const step = {...opening,lines:[['1202:basic:e1'],[]]};
const damage = 12345.67;
const stage = {model:2,period:period.id,mode:period.mode,name:period.name,floor:1,scope:'both',goal:'zero',
  rounds:30,limit:10,thresholds:[10,20],bonus:null,star:false,hasThird:false,totalNodes:2,
  env:'这是用于体验界面的虚构演练，数值不代表实战。',seed:7,turbulence:0};
function state(side, played) {
  const active = side===1?'1206':played?'1002':'1202';
  const party = defaults[side].map((id,i)=>{
    const u = roster[id][0];
    const {atk,spd,crit_rate,crit_dmg} = u;
    return {...u,current:u.hp,energy:played&&id==='1202'?80:60,eta:id===active?0:10*(i+1),
      fx:[],effects:[],effective:{atk,spd,crit_rate,crit_dmg},resourceInfo:null,
      damage:played?({1202:10000,1013:2345.67}[id]||0):0,healing:0};
  });
  const enemies = [1,2,3].map(i=>({key:`e${i}`,id:9000+i,name:`演练靶 ${i}`,hp:20000-(played&&i===1?damage:0),
    maximum:20000,phase:1,phases:1,level:80,weak:['Ice','Thunder'],tough:played&&i===1?20:30,maxTough:30,
    fx:[],effects:[],eta:50+i*5,core:false}));
  const basic = enemies.map(e=>`${active}:basic:${e.key}`);
  const targets = active==='1202'?defaults[0]:enemies.map(e=>e.key);
  const choices = [...basic,...targets.map(t=>`${active}:skill:${t}`)];
  const log = played?[['1202','basic','停云 · 普通攻击',10000],['1013','follow','黑塔 · 追加攻击',2345.67]].map(
    ([actor,kind,text,amount])=>({actor,kind,text,amount,av:70,wave:1,step:1,sp:4,targets:['e1'],hits:{e1:amount}})):[];
  return {outcome:'playing',side,av:played?80:70,cycles:0,damage:played?damage:0,progress:played?0.2:0,score:null,
    kills:0,breaks:0,fallen:0,gold:0,party,enemies,active,sp:played?4:3,ready:[],choices,wave:1,waves:1,
    waveAv:played?80:70,reserve:0,blessing:'',jokes:0,extraSpirit:0,stacks:0,log,commands:played?step.lines[0]:[]};
}
function run(played) {
  const states = [state(0,played),state(1,false)];
  return {stage,states,result:{complete:false,passed:false,gold:0,cycles:0,fallen:0,score:0,
    av:states[0].av,rule:'演示首步',full:false,progress:states[0].progress/2}};
}
function snapshot({av,sp,wave,cycles,party,enemies}) {
  return {av,sp,wave,cycles,party:party.map(({id,name,current,energy,fx,effective,resourceInfo})=>
    ({id,name,hp:current,energy,fx,effective,resourceInfo})),
    enemies:enemies.map(({key,name,hp,tough,phase,fx})=>({key,name,hp,tough,phase,fx}))};
}
const first = run(false), next = run(true);
const inspection = {before:snapshot(first.states[0]),after:snapshot(next.states[0]),damage,effects:[],resourceChanges:[],
  choices:first.states[0].choices.map(command=>({command,label:command===step.lines[0][0]?'停云 · 普攻 → E1':command}))};
function sample(name,path,body,response,status=200) {
  return {case:name,method:'POST',path:`/lab/${path}`,body,status,response};
}
const cases = [sample('options','options',{},options),sample('opening','run',opening,first),sample('step','run',step,next),
  sample('inspect','axis',{...step,edit:{node:0,index:0,mode:'inspect'}},inspection),
  sample('stale-pin','run',{...opening,pin:'stale'},{error:'数据已变，请重新开局。'},422),
  sample('illegal-step','run',{...opening,lines:[['wait'],[]]},{error:'第 1 步指令不合法。'},422)];
const file = require('node:path').join(__dirname,'examples/demo.json');
const bytes = JSON.stringify({source:'taibusi-demo: fictional interface examples, not engine results',pin,cases},null,2)+'\n';
if(process.argv.includes('--check')) assert.ok(fs.readFileSync(file,'utf8')===bytes,'Regenerate demo.json with node contracts/v1/demo.cjs');
else fs.writeFileSync(file,bytes);
