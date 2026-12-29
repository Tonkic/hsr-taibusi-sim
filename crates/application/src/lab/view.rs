//! Display rounding is applied only at the wire boundary.
use super::{events::*, *};
use star_engine::{Effects, Fx};
pub(super) fn round(x: f64, digits: usize) -> f64 {
    format!("{x:.digits$}").parse().unwrap()
}
fn labels(f: &Effects) -> Vec<String> {
    f.items
        .iter()
        .map(|e| format!("{}·{}", meta(e.key).1, e.turns))
        .collect()
}
fn active(s: &State<'_>, f: &Effects) -> Value {
    Value::Array(f.items.iter().map(|e| effect(s, e)).collect())
}
fn resource(s: &State<'_>, i: usize) -> Value {
    let Some(r) = &s.job.team[i].resource else {
        return Value::Null;
    };
    let a = &s.allies[i];
    let v = if r.charge { a.charge } else { a.meter };
    let mut info = json!({"key":r.key,"label":r.label,"cap":r.cap,"value":v});
    if let Some(speed) = r.speed(v) {
        info["summon"] = json!({"name":match r.key{"fuyuan"=>"浮元","concerto"=>"协奏倒计时",_=>"神君"},"speed":speed,"eta":(a.hp>0.).then(||round(a.summon/speed,2))})
    }
    info
}
pub(super) fn outcome(end: End) -> &'static str {
    match end {
        End::Playing => "playing",
        End::Win => "win",
        End::Loss => "loss",
        End::Timeout => "timeout",
        End::Exhausted => "exhausted",
    }
}
impl Lab {
    fn snapshot(&self, s: &State<'_>, display: Option<&[Value]>) -> Value {
        let full = display.is_some();
        let party:Vec<_>=s.allies.iter().enumerate().map(|(i,a)|{
   let u=&s.job.team[i];
   let mut p=if let Some(rows)=display{
    let mut p=rows[i].clone();
    if s.job.model>=2{p["hp"]=s.max_hp(i).into();p["resource"]=a.meter.into();p["charge"]=a.charge.into();p["summon"]=a.summon.into();p["cardStacks"]=a.stack.into();p["resourceInfo"]=resource(s,i);}
    p["current"]=round(a.hp,2).into();p["eta"]=json!((a.hp>0.).then(||round(a.dist/s.speed(i),2)));p["effects"]=active(s,&a.fx);p["damage"]=round(a.damage,2).into();p["healing"]=round(a.healing,2).into();p
   }else{json!({"id":u.id,"name":self.roster.0[&u.id].input.definition.name,"hp":round(a.hp,2),"resourceInfo":resource(s,i)})};
   if full && (s.singing(i)||s.job.model==4&&s.paused(i)){p["eta"]=Value::Null;}
   if s.job.model==4 {
       let r=&a.runtime;
       let eta=|at:Option<f64>|at.filter(|_|a.hp>0.).map(|v|round((v-s.av).max(0.),3));
       p["mechanics"]=json!({"gauge":u.gauge(),"points":r.points,"phase":r.phase,"bank":round(r.bank,3),"charges":r.charges,"partner":r.partner.map(|j|&s.job.team[j].id),"mark":r.marked.filter(|&n|s.enemies.iter().any(|e|e.serial==n)).map(|n|format!("e{n}")),"cooldown":r.cooldown,"companionEta":eta(r.clock),"deadlineEta":eta(r.deadline),"shield":round(a.fx.get(Fx::Barrier),2),"revived":r.revived,"applause":r.applause});
       p["mechanics"]["elation"]=json!(s.elation_rating(i));
       p["mechanics"]["effectiveApplause"]=json!(s.award_count(i));
       p["mechanics"]["extraTurn"]=json!(s.in_extra_turn(i));
       if u.kit == star_engine::Kit::Rules(star_engine::Rule::Highscore) {
           let [sword,bomb,beans]=r.loot_rewards;
           let chance=if a.hp>0. && r.phase>0 && s.award_count(i)>0 {r.loot_chance} else {0.};
           p["mechanics"]["loot"]=json!({"chance":chance,"fixed":r.fixed_boxes,"paid":sword+bomb+beans-r.fixed_boxes,"sword":sword,"bomb":bomb,"beans":beans});
       }
       if u.card == 23057 {
           p["mechanics"]["galaxyBasicsNeeded"]=json!((u.cp[3] as usize).saturating_sub(r.galaxy_basics));
       }
       if a.erosion>0. || a.renewed || a.wind_turns>0 {
           p["mechanics"]["erosion"]=round(a.erosion,2).into();p["mechanics"]["renewed"]=a.renewed.into();
           p["mechanics"]["windStacks"]=a.wind_stacks.into();p["mechanics"]["windTurns"]=a.wind_turns.into();
       }
       if let Some(r) = &s.strife {
           p["mechanics"]["glory"]=r.glory[i].into();
       }
       if s.strife.is_some() || s.enemies.iter().any(|e|e.feast.is_some()) {
           p["mechanics"]["recoveryCap"]=round(s.recovery_cap(i),2).into();
       }
   }
   p["energy"]=round(a.energy,2).into();p["fx"]=json!(labels(&a.fx));p["effective"]=json!({"atk":s.atk(i),"spd":s.speed(i),"crit_rate":s.crit(i),"crit_dmg":s.crit_damage(i)});p
  }).collect();
        let wave = &s.job.waves[s.wave];
        let enemies:Vec<_>=s.enemies.iter().enumerate().map(|(k,e)|{
   let m=s.monster(k);let mut v=json!({"key":format!("e{}",e.serial),"name":m.name,"hp":round(e.hp,2),"tough":round(e.tough,2),"phase":e.phase+1,"fx":labels(&e.fx)});
   if s.job.model == 4 {
       v["elationDebt"]=round(e.elation_debt,2).into();
       v["availableHpCap"]=round(m.bars[e.phase]-e.elation_debt,2).into();
       if let Some(i)=e.captive { v["captive"]=json!(s.job.team[i].id); }
       if m.script.layers()>0 { v["armorLayers"]=e.plating.into(); }
       if let Some(n)=e.owner_serial {v["summoner"]=json!(format!("e{n}"));}
       if let Some(f)=e.feast {v["feast"]=json!({"target":s.job.team[f.target].id,"stacks":f.stacks,"stolenAtk":round(f.attack(),2)});}
       let a=&e.invasion;
       use star_engine::EnemyScript::{Rocker,Griffin,Swarm,Larva,Archer};
       if matches!(m.script,Rocker|Griffin|Swarm|Larva|Archer) || a.haste>0 || a.sleep>0 {
           v["encounter"]=json!({"rehearsal":a.rehearsal,"excited":a.excited,"exposed":a.exposed,"sleep":a.sleep,"haste":a.haste,"charging":a.charging,"rival":a.rival.map(|i|&s.job.team[i].id),"choosing":a.choosing,"instinct":a.instinct,"deaths":a.deaths,"collapsed":a.collapsed,"storedHeal":round(a.regen,2),"vulnerability":round(s.invasion_vulnerability(k),4),"speed":round(s.enemy_speed(k),4)});
           if m.script==Larva {v["splitCooldown"]=a.split_cd.into();}
       }
   }
   if full{
    let speed=s.enemy_speed(k);
    v["id"]=m.id.into();v["maximum"]=m.bars[e.phase].into();v["phases"]=m.bars.len().into();v["level"]=m.level.into();v["weak"]=json!(m.elements);v["tough"]=e.tough.into();v["maxTough"]=m.tough.into();v["effects"]=active(s,&e.fx);v["core"]=(Some(e.index)==wave.leader).into();v["eta"]=json!((speed>0.&&!m.proxy).then(||round(e.dist/speed,2)));
   }v
  }).collect();
        let mut snapshot = json!({"av":round(s.av,if full{4}else{3}),"sp":s.sp,"wave":s.wave+1,"cycles":s.rounds,"party":party,"enemies":enemies});
        if s.job.model == 4 {
            snapshot["punchlines"] = s.punchlines.into();
            snapshot["effectivePunchlines"] = s.punch_count().into();
            snapshot["debtLoss"] = round(s.debt_loss, 2).into();
            if s.job.waves.iter().any(|w| {
                w.conquest.is_some()
                    || w.group
                        .iter()
                        .any(|m| m.script != star_engine::EnemyScript::Basic)
            }) {
                snapshot["recoilLoss"] = round(s.recoil, 2).into();
                snapshot["summonDamage"] = round(s.summon_damage, 2).into();
                snapshot["summonDebtLoss"] = round(s.summon_debt, 2).into();
                snapshot["summonRecoilLoss"] = round(s.summon_recoil, 2).into();
                snapshot["enemyHeal"] = round(s.enemy_heal, 2).into();
                snapshot["encounterWarning"] = "敌方脚本近似：轮换、回能、召唤属性、次分裂、侵蚀与风化、彩排、吞噬与受征服时序未实测，部分控制未实现。机制失血不计入队员伤害，额外召唤物不计入目标进度。".into();
            }
            if let Some(r) = &s.strife {
                snapshot["strife"] = json!({"layers":r.layers,"titan":r.titan,"protected":r.protected,"lanceEta":round((r.lance_at-s.av).max(0.),3)});
            }
            snapshot["ahaEta"] = json!(s.aha_at.map(|at| round((at - s.av).max(0.), 3)));
        }
        if s.job.model >= 3 {
            snapshot["spCap"] = json!(s.sp_cap());
        }
        snapshot
    }
    pub(super) fn inspect(&self, before: &State<'_>, after: &State<'_>) -> Value {
        let choices: Vec<_> = before
            .choices()
            .into_iter()
            .map(|c| json!({"command":c.text(before.job),"label":self.label(before,c,true)}))
            .collect();
        json!({"before":self.snapshot(before,None),"after":self.snapshot(after,None),"effects":changes(after),"resourceChanges":resources(after),"damage":round(after.damage-before.damage,2),"choices":choices})
    }
    pub(super) fn view(&self, s: &State<'_>, commands: &Value, party: &[Value]) -> Value {
        let log: Vec<_> = s.log.iter().map(|n| self.note(s, n)).collect();
        let gold = party
            .iter()
            .map(|v| v["gold"].as_u64().unwrap())
            .sum::<u64>();
        let ready: Vec<_> = s
            .living()
            .filter(|&i| !s.choosing_rival() && s.ready(i))
            .map(|i| &s.job.team[i].id)
            .collect();
        let choices: Vec<_> = s.choices().iter().map(|c| c.text(s.job)).collect();
        let mut v = json!({"outcome":outcome(s.end),"side":s.job.side,"damage":round(s.damage,2),"progress":round(s.progress(),8),"score":s.score(),"kills":s.kills,"breaks":s.breaks,"fallen":s.allies.len()-s.living().count(),"gold":gold,"active":s.active.map(|i|&s.job.team[i].id),"ready":ready,"choices":choices,"waves":s.job.waves.len(),"waveAv":round(s.wave_av,3),"reserve":s.job.waves[s.wave].group.len()-s.spawned,"blessing":encounter::FIELDS[s.job.field],"jokes":s.jokes,"extraSpirit":s.jokes*2,"stacks":s.stacks,"log":log,"commands":commands});
        if let Value::Object(fields) = self.snapshot(s, Some(party)) {
            v.as_object_mut().unwrap().extend(fields)
        }
        v
    }
}
