use super::{
    random::Random,
    scenario::{Kit, ACTIONS},
    *,
};
use star_domain::{equipment::Stat::*, Element};
const BASE: f64 = 3767.5533;
const GAUGE: f64 = 10000.;
fn defense(level: f64, target: f64) -> f64 {
    let f = 200. + 10. * level;
    f / (f + target.max(0.))
}
#[derive(Default)]
struct Actor {
    hp: f64,
    energy: f64,
    turns: usize,
    dist: f64,
    cooldown: usize,
    pen: f64,
    regen: Option<(usize, f64, usize)>,
}
struct Dot {
    source: usize,
    base: f64,
    be: f64,
    def: f64,
    res: f64,
    ticks: u8,
}
struct Battle<'a> {
    scene: &'a Scenario,
    actors: Vec<Actor>,
    rng: Random,
    hp: f64,
    tough: f64,
    dist: f64,
    sp: u8,
    av: f64,
    slow: f64,
    slow_turns: usize,
    dots: Vec<Dot>,
    events: Vec<Value>,
    summary: bool,
}
// In summary mode only healing events are needed by battle-based gear ranking.
macro_rules! log {
    ($b:expr,$idx:expr,$kind:literal,$detail:tt) => {
        if !$b.summary || matches!($kind, "heal" | "regen") {
            let mut item = json!($detail);
            item["kind"] = json!($kind);
            item["sp"] = json!($b.sp);
            item["actor"] = json!($b.scene.team.get($idx).map_or("enemy", |m| m.id.as_str()));
            item["av"] = json!(format!("{:.6}", $b.av).parse::<f64>().unwrap());
            $b.events.push(item);
        }
    };
}
const ENEMY: usize = usize::MAX;
impl Battle<'_> {
    fn lowest(&self) -> Option<usize> {
        let pct = |i: usize| self.actors[i].hp / self.scene.team[i].build.stats.hp;
        (0..self.actors.len())
            .filter(|&i| self.actors[i].hp > 0.)
            .min_by(|&a, &b| pct(a).total_cmp(&pct(b)))
    }
    fn charge(&mut self, i: usize, amount: f64) {
        let m = &self.scene.team[i];
        let a = &mut self.actors[i];
        a.energy = m
            .cap
            .min(a.energy + amount * (1. + m.build.stats.mods.get(SPRatioBase)));
    }
    fn heal(&mut self, i: usize, target: usize, base: f64, regen: bool) {
        let src = &self.scene.team[i];
        let to = &self.scene.team[target];
        let a = &mut self.actors[target];
        if !regen && to.kit == Kit::Hunter && a.cooldown == 0 {
            a.pen = to.params[3][0];
            a.cooldown = to.params[3][1] as usize;
        }
        let max = to.build.stats.hp;
        let mut ratio = src.build.stats.mods.get(HealRatioBase);
        if a.hp <= max * src.params[3][0] {
            ratio += src.params[3][1];
        }
        let amount = (max - a.hp).min(base * (1. + ratio));
        a.hp += amount;
        if regen {
            log!(self,i,"regen",{"target":to.id,"amount":amount,"hp":a.hp});
        } else {
            log!(self,i,"heal",{"target":to.id,"amount":amount,"hp":a.hp});
        }
    }
    fn attack(&mut self, i: usize, action: usize) {
        let m = &self.scene.team[i];
        let s = &m.build.stats;
        let e = &self.scene.enemy;
        let p = &m.params[action];
        let plan = &m.hits[action];
        let scale = p[0]
            + if action == 2 && self.slow_turns > 0 {
                p[1]
            } else {
                0.
            };
        let rate = s.crit_rate
            + if self.actors[i].turns < m.build.crit_turns {
                m.build.opening_crit
            } else {
                0.
            };
        let bonus =
            1. + (s.mods.get(m.element.bonus()) + if action == 0 { s.basic_bonus } else { 0. });
        let def = defense(80., 200. + 10. * e.level);
        let res = 1. - (m.res - self.actors[i].pen).max(-1.);
        let mut critical = false;
        for (j, &(share, points)) in plan.iter().enumerate() {
            if self.hp == 0. {
                break;
            }
            let crit = self.rng.draw() < rate;
            critical |= crit;
            let before = self.tough;
            if m.weak {
                self.tough = (before - points).max(0.);
            }
            let tough = if before > 0. { 0.9 } else { 1. };
            let scale = scale * share;
            let multiplier = 1. + if crit { s.crit_dmg } else { 0. };
            let amount = self
                .hp
                .min(s.atk * scale * bonus * multiplier * tough * def * res);
            self.hp -= amount;
            log!(self,i,"damage",{"action":ACTIONS[action],"amount":amount,"enemy_hp":self.hp,"toughness":self.tough,"crit":crit,"factors":{"atk":s.atk,"scale":if plan.len()==1 && scale.fract()==0.{json!(scale as i64)}else{json!(scale)},"bonus":bonus,"crit":multiplier,"toughness":tough,"defense":def,"resistance":res}});
            self.hit_index(j, plan.len());
            if before > 0. && self.tough == 0. && self.hp > 0. {
                self.dist += GAUGE * 0.25;
                let strength = 0.5 + e.toughness / 40.;
                let base = BASE * (1. + s.mods.get(BreakDamageAddedRatioBase));
                let (element, dot) = match m.element {
                    Element::Wind => (1.5, BASE * if e.elite { 3. } else { 1. }),
                    Element::Physical => (
                        2.,
                        (e.hp * if e.elite { 0.07 } else { 0.16 }).min(2. * BASE * strength),
                    ),
                    _ => unreachable!("only registered classic elements"),
                };
                let amount = self.hp.min(base * element * strength * def * res);
                self.hp -= amount;
                log!(self,i,"break",{"amount":amount,"enemy_hp":self.hp,"toughness":self.tough,"factors":{"base":base,"element":element,"strength":strength,"defense":def,"resistance":res}});
                self.hit_index(j, plan.len());
                let d = Dot {
                    source: i,
                    base: dot,
                    be: base / BASE,
                    def,
                    res: 1. - m.res,
                    ticks: 2,
                };
                if let Some(old) = self.dots.iter_mut().find(|x| x.source == i) {
                    *old = d;
                } else {
                    self.dots.push(d);
                }
            }
        }
        self.actors[i].pen = 0.;
        if action == 1
            && critical
            && self.hp > 0.
            && self.rng.draw()
                < p[3] * (1. + s.mods.get(StatusProbabilityBase)) * (1. - e.effect_res)
        {
            self.slow = p[1];
            self.slow_turns = p[2] as usize;
            log!(self,i,"slow",{"ratio":self.slow,"turns":self.slow_turns});
        }
    }
    fn hit_index(&mut self, j: usize, len: usize) {
        if !self.summary && len > 1 {
            let event = self.events.last_mut().unwrap();
            event["hit"] = json!(j + 1);
            event["hit_count"] = json!(len);
        }
    }
    fn execute(&mut self, i: usize, mut action: usize) {
        match action {
            2 => self.actors[i].energy = 0.,
            1 if self.sp > 0 => self.sp -= 1,
            _ => {
                action = 0;
                self.sp = (self.sp + 1).min(5);
            }
        }
        log!(self,i,"cast",{"action":ACTIONS[action]});
        let m = &self.scene.team[i];
        let p = &m.params[action];
        let hp = m.build.stats.hp;
        match (m.kit, action) {
            (Kit::Medic, 1) => {
                let target = self.lowest().unwrap();
                self.heal(i, target, hp * p[0] + p[3], false);
                self.actors[target].regen = Some((i, hp * p[1] + p[4], p[2] as usize));
            }
            (Kit::Medic, 2) => {
                for j in 0..self.actors.len() {
                    if self.actors[j].hp > 0. {
                        self.heal(i, j, hp * p[0] + p[1], false);
                    }
                }
            }
            _ => self.attack(i, action),
        }
        self.charge(i, [20., 30., 5.][action]);
        log!(self,i,"energy",{"energy":self.actors[i].energy});
    }
    fn interrupts(&mut self) {
        for (i, m) in self.scene.team.iter().enumerate() {
            if self.hp > 0.
                && self.actors[i].hp > 0.
                && self.actors[i].energy >= m.cap
                && (m.kit == Kit::Hunter
                    || self
                        .actors
                        .iter()
                        .zip(&self.scene.team)
                        .any(|(a, u)| a.hp > 0. && a.hp < u.build.stats.hp))
            {
                self.execute(i, 2);
            }
        }
    }
    fn turn(&mut self, i: usize) {
        if let Some((src, amt, ticks)) = self.actors[i].regen.take() {
            self.heal(src, i, amt, true);
            if ticks > 1 {
                self.actors[i].regen = Some((src, amt, ticks - 1));
            }
        }
        let a = &mut self.actors[i];
        a.cooldown = a.cooldown.saturating_sub(1);
        let m = &self.scene.team[i];
        let action = match m.kit {
            Kit::Hunter => m.rotation[a.turns % m.rotation.len()],
            Kit::Medic => {
                let j = self.lowest().unwrap();
                usize::from(
                    self.actors[j].hp < self.scene.team[j].build.stats.hp * self.scene.heal_at,
                )
            }
        };
        self.execute(i, action);
        self.actors[i].turns += 1;
    }
    fn enemy_turn(&mut self) {
        let e = &self.scene.enemy;
        for d in &mut self.dots {
            let tough = if self.tough > 0. { 0.9 } else { 1. };
            let amount = self.hp.min(d.base * d.be * d.def * d.res * tough);
            self.hp -= amount;
            log!(self,d.source,"dot",{"amount":amount,"enemy_hp":self.hp,"toughness":self.tough,"element":self.scene.team[d.source].element,"factors":{"base":d.base,"be":d.be,"defense":d.def,"resistance":d.res,"toughness":tough}});
            d.ticks -= 1;
            if self.hp == 0. {
                return;
            }
        }
        self.dots.retain(|d| d.ticks > 0);
        if self.tough == 0. {
            self.tough = e.toughness;
            log!(self,ENEMY,"recover",{"toughness":self.tough});
        }
        let living = || {
            self.actors
                .iter()
                .enumerate()
                .filter(|(_, a)| a.hp > 0.)
                .map(|(i, _)| i)
        };
        let weight = |i: usize| self.scene.team[i].build.stats.taunt;
        let draw = self.rng.draw() * living().map(weight).sum::<f64>();
        let mut cumulative = 0.;
        let j = living()
            .find(|&i| {
                cumulative += weight(i);
                draw < cumulative
            })
            .unwrap_or_else(|| living().next_back().unwrap());
        let target = &self.scene.team[j];
        let amount = self.actors[j]
            .hp
            .min(e.attack * defense(e.level, target.build.stats.def));
        self.actors[j].hp -= amount;
        if self.actors[j].hp > 0. {
            self.charge(j, e.hit_energy);
        }
        log!(self,ENEMY,"incoming",{"target":target.id,"amount":amount,"hp":self.actors[j].hp,"energy":self.actors[j].energy});
        if self.slow_turns > 0 {
            self.slow_turns -= 1;
            if self.slow_turns == 0 {
                self.slow = 0.;
                log!(self, ENEMY, "expire_slow", {});
            }
        }
    }
    fn run(&mut self, seed: u64) -> Value {
        self.interrupts();
        while self.hp > 0. && self.lowest().is_some() {
            let speed = self.scene.enemy.spd * (1. - self.slow);
            let (mut who, mut dt) = (ENEMY, f64::INFINITY);
            for (i, a) in self.actors.iter().enumerate() {
                if a.hp > 0. {
                    let next = a.dist / self.scene.team[i].build.stats.spd;
                    if next < dt {
                        dt = next;
                        who = i;
                    }
                }
            }
            if self.dist / speed < dt {
                who = ENEMY;
                dt = self.dist / speed;
            }
            if self.av + dt > self.scene.limit + 1e-9 {
                self.av = self.scene.limit;
                break;
            }
            self.av += dt;
            for (a, m) in self.actors.iter_mut().zip(&self.scene.team) {
                if a.hp > 0. {
                    a.dist = (a.dist - m.build.stats.spd * dt).max(0.);
                }
            }
            self.dist = (self.dist - speed * dt).max(0.);
            if who == ENEMY {
                self.dist = GAUGE;
                self.enemy_turn();
            } else {
                self.actors[who].dist = GAUGE;
                self.turn(who);
            }
            self.interrupts();
        }
        let outcome = if self.hp == 0. {
            "win"
        } else if self.lowest().is_none() {
            "loss"
        } else {
            "timeout"
        };
        let mut result = json!({"seed":seed,"outcome":outcome,"av":self.av,"damage":self.scene.enemy.hp-self.hp});
        result["events"] = Value::Array(std::mem::take(&mut self.events));
        if !self.summary {
            result["enemy_hp"] = json!(self.hp);
            result["sp"] = json!(self.sp);
            for (a, m) in self.actors.iter().zip(&self.scene.team) {
                result["team"][&m.id] =
                    json!({"hp":a.hp,"energy":a.energy,"turns":a.turns,"panel":m.build.view});
            }
        }
        result
    }
}
impl Scenario {
    pub fn trial(&self, seed: u64, summary: bool) -> Value {
        let actors = self
            .team
            .iter()
            .map(|m| Actor {
                hp: m.build.stats.hp,
                energy: m.energy,
                dist: GAUGE,
                ..Default::default()
            })
            .collect();
        Battle {
            scene: self,
            actors,
            rng: Random::new(seed),
            hp: self.enemy.hp,
            tough: self.enemy.toughness,
            dist: GAUGE,
            sp: self.sp,
            av: 0.,
            slow: 0.,
            slow_turns: 0,
            dots: vec![],
            events: vec![],
            summary,
        }
        .run(seed)
    }
}
