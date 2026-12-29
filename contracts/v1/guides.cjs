// Contract generator only. No guide text, inventory or snapshot embedded.
module.exports = ({S,post,ref,obj,arr,map,choice,nullable,num,int,i,str,bool,strings,id,ids,hash,items,cones,weights,counts,levels,worn}) => {
  const closed=(props,keys)=>({...obj(props,keys),additionalProperties:false});
  const four=x=>arr(x,4,4), rank=ref('Rank'), link=obj({id,num:i});
  S.CombatRequest=closed({id,eidolon:rank},[]);
  S.CombatCoverage=obj({models:arr(int(1,4)),labAvailable:bool,classic:bool,missingEidolons:nullable(arr(int(1,6)))});
  S.ResolvedSkill=obj({baseLevel:nullable(i),rankBonus:i,level:nullable(i),params:nullable(arr(num)),traceId:nullable(id),appliedRanks:ids});
  S.CombatForm=obj({anchors:map(id),skills:ids,rankIds:arr(id,6,6),traceBonuses:map(num)});
  S.CombatCharacter=obj({id,name:str,element:str,path:str,rarity:i,max_sp:nullable(num),skills:ids,skill_trees:ids,ranks:ids,
    promotions:arr({type:'object'}),alternateForms:ids,rankIds:ids,resolved:map(ref('ResolvedSkill')),
    forms:map(ref('CombatForm')),unlinkedSkills:ids,
    coverage:{allOf:[ref('CombatCoverage'),obj({noParams:ids,unresolvedLevel:ids})]}});
  S.CombatSkill=obj({id,name:str,type:str,max_level:i,params:levels});
  S.CombatTrace=obj({id,max_level:i,level_up_skills:arr(link),params:levels,levels:arr({type:'object'})});
  S.CombatData=obj({release:hash,eidolon:rank,characters:map(ref('CombatCharacter')),skills:map(ref('CombatSkill')),
    traces:map(ref('CombatTrace')),eidolons:map(obj({id,name:str,rank:int(1,6),level_up_skills:arr(link)})),counts});
  post('/combat/data','CombatRequest','CombatData','同源只读。省略 id 为全量；默认 E0。按引用取技能、形态与星魂；null 不表示零。coverage.models 为当前星魂可编译模型，不表示机制全覆盖。');

  const pins={release:hash,digest:hash}, tiers=arr(strings), raw=arr(ref('Relic'),0,5000);
  S.GuideTarget=obj({stat:str,value:num,plus:bool,unit:str,condition:str});
  S.GuideBuild=obj({name:str,version:str,notes:strings,gear:arr(obj({outer:arr(tiers,0,2),inner:tiers,conditions:strings}),1),
    mains:map(tiers),substats:arr(arr(obj({stat:str,gain:nullable(num)}))),subText:str,panel:arr(ref('GuideTarget')),
    cones:arr(obj({id,rank:nullable(int(1,5))}))});
  S.GuideProfile=obj({ids,name:str,aliases:str,role:str,path:str,element:str,builds:arr(ref('GuideBuild'))});
  S.GuideTeam=obj({name:str,tier:choice('T0','T1','T2'),version:str,notes:strings,environments:strings,details:strings,records:arr(strings),
    members:four(obj({profile:i,config:str,build:nullable(i),override:ref('GuideBuild')},['profile','config','build']))});
  S.GuideBook=obj({...pins,schema:{const:1},source:str,title:str,versions:strings,tierScope:str,counts,profiles:arr(ref('GuideProfile')),
    teams:arr(ref('GuideTeam')),relics:map(obj({name:str,profiles:arr(i),mains:map(strings),notes:strings}))});
  post('/guides/list','Empty','GuideBook','同源本机离线攻略；未导入、摘要或快照不符为 503。数组下标零基。优先级分层，层内等价，* 表示其他。队伍评级仅同角色比较。');

  const selection={branch:i,eidolon:rank}, team={team:i,protagonist:id};
  const request=(action,fields,required)=>closed({action:{const:action},...pins,...fields},['action',...required]);
  const single=(action,extra={})=>({...request(action,{id,build:i,team:i,...selection,...extra},['id',...Object.keys(extra)]),oneOf:[{required:['build']},{required:['team']}]});
  const opt={...S.OptimizeRequest.properties,unknown:bool}; delete opt.weights; delete opt.sets;
  S.GuideOptimizeInput=closed(opt,['build','items']);
  S.GuideAllocationInput=closed({items,cones,borrow:bool,unknown:bool,countBy:choice('item','copy'),cap:int(0,48)},['items','cones']);
  S.GuideRequest={oneOf:[single('preview'),single('score',{items:raw}),single('optimize',{combination:i,input:ref('GuideOptimizeInput')}),
    request('team',{...team,choices:four(closed(selection,[]))},['team']),
    request('allocate',{...team,choices:four(closed({...selection,combination:i},['combination'])),input:ref('GuideAllocationInput')},['team','choices','input']),
    request('retain',{items:raw},['items'])]};
  S.GuidePreview=obj({id,eidolon:rank,build:ref('GuideBuild'),branch:i,combinations:arr(obj({sets:map({enum:[2,4]}),tiers:arr(i)}),1),
    weights,source:str,coverage:ref('CombatCoverage'),model2Cones:map(str),model2Sets:map(str),conditionsChecked:{const:false}});
  const targets=arr(obj({target:ref('GuideTarget'),staticValue:num,gap:nullable(num)}));
  const result=(action,fields,base=[])=>({allOf:[obj({action:{const:action},...pins,...fields}),...base]});
  const preview=ref('GuidePreview'), member={config:str,override:bool};
  const lineup={team:ref('GuideTeam'),tierScope:str,missingModel2:ids,missingModel3:ids,missingModel4:ids};
  S.GuideResponse={oneOf:[result('preview',{},[preview]),result('score',{scoring:ref('Scores')},[preview]),
    result('optimize',{combination:i,optimization:{allOf:[ref('Optimized'),obj({results:arr(obj({targets}))})]}},[preview]),
    result('team',{...lineup,members:four({allOf:[preview,obj(member)]})}),
    result('allocate',{...lineup,members:four({allOf:[preview,obj({...member,combination:i,equipment:obj({indexes:arr(i,6,6),coneIndex:i,panel:ref('Panel'),targets})})]}),
      allocation:obj({worn,gold:i,staticOnly:{const:true}})}),
    result('retain',{advisoryOnly:{const:true},pieces:arr(obj({index:i,set:id,slot:str,main:str,covered:bool,mainMatch:nullable(bool),profiles:nullable(arr(i))}))})]};
  post('/guides/apply','GuideRequest','GuideResponse','同源、零基。建议回传 release/digest；多分支必须指定 branch，优化及分配显式选择 combination。静态试装不写回；条件目标 gap=null，未覆盖不代表丢弃。optimize/allocate 共用搜索许可。');
};
