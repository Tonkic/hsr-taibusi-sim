use super::*;
use Subject::{Ally as A, Enemy as E};
pub const GAUGE: f64 = 10000.;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Basic,
    Skill,
    Ult,
    Wait,
    Extra,
    Follow,
    Thunder,
    Rival,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Choice {
    pub actor: usize,
    pub action: Action,
    pub target: usize,
    pub serial: usize,
    pub boost: u8,
}
impl Choice {
    pub fn key(self, j: &Job) -> String {
        if self.target == usize::MAX {
            "*".into()
        } else if self.serial != 0 {
            format!("e{}", self.serial)
        } else {
            j.team[self.target].id.clone()
        }
    }
    pub fn text(self, j: &Job) -> String {
        if self.action == Action::Wait {
            return "wait".into();
        }
        if self.action == Action::Rival {
            return format!("rival:{}", j.team[self.actor].id);
        }
        format!(
            "{}:{}:{}",
            j.team[self.actor].id,
            if self.boost == 0 {
                ["basic", "skill", "ult"][self.action as usize]
            } else {
                ["", "basic1", "basic2", "basic3"][self.boost as usize]
            },
            self.key(j)
        )
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Playing,
    Win,
    Loss,
    Timeout,
    Exhausted,
}
#[derive(Clone, Default)]
pub struct Ally {
    pub runtime: Runtime,
    pub hp: f64,
    pub energy: f64,
    pub dist: f64,
    pub fx: Effects,
    pub turns: usize,
    pub charge: usize,
    pub cooldown: f64,
    pub penetration: f64,
    pub extra: bool,
    pub damage: f64,
    pub healing: f64,
    pub meter: usize,
    pub summon: f64,
    pub stack: usize,
    pub used: bool,
    pub stored: f64,
    pub next: bool,
    pub boosted: bool,
    pub ults: usize,
    pub extra_speed: f64,
    pub moon: i8,
    pub regen: f64,
    pub moon_cd: f64,
    pub permanent: f64,
    pub team_atk: f64,
    pub rate: f64,
    pub cd: f64,
    pub merit: usize,
    pub mark: usize,
    pub prior: bool,
    pub saved: bool,
    pub bless_kill: bool,
    pub pending: bool,
    pub advance_cd: usize,
    pub follow_ready: bool,
    pub extra_skill: bool,
    pub flags: u8,
    pub combo: usize,
    pub combo_card: usize,
    pub attack_targets: u8,
    pub(crate) follow_parent_negative: bool,
    pub concerto_atk: f64,
    pub dream_pending: bool,
    pub dragon_hit: usize,
    pub dragon_crit: usize,
    pub erosion: f64,
    pub renewed: bool,
    pub wind_stacks: u8,
    pub wind_turns: u8,
    pub(crate) wind_source: usize,
}
#[derive(Clone, Default)]
pub struct Invasion {
    pub rehearsal: bool,
    pub excited: bool,
    pub exposed: u8,
    pub sleep: u8,
    pub haste: u8,
    pub charging: bool,
    pub rival: Option<usize>,
    pub choosing: bool,
    pub instinct: u8,
    pub deaths: u8,
    pub split_cd: u8,
    pub collapsed: bool,
    pub regen: f64,
}
#[derive(Clone)]
pub struct Enemy {
    pub index: usize,
    pub serial: usize,
    pub phase: usize,
    pub hp: f64,
    pub elation_debt: f64,
    pub captive: Option<usize>,
    pub owner_serial: Option<usize>,
    pub plating: u8,
    pub feast: Option<Feast>,
    pub(crate) moves: usize,
    pub invasion: Invasion,
    pub tough: f64,
    pub dist: f64,
    pub fx: Effects,
    pub crossed: bool,
    pub extended: bool,
    floating: bool,
}
#[derive(Clone, Debug)]
pub enum Motion {
    Wave(usize),
    Phase(usize, usize),
    Link,
    Strife(StrifeEvent),
    Recover(usize),
    Dot(usize, usize, Fx),
    Enemy(usize, usize),
    Heal(usize),
    Field(u32),
    Break(usize, usize),
    IceBreak,
    Plum,
    Moon(i8),
    Wait,
    Player(Choice, Vec<usize>),
    Follow(usize, usize),
}
#[derive(Clone, Debug)]
pub struct Note {
    pub wave: usize,
    pub av: f64,
    pub sp: i32,
    pub step: usize,
    pub amount: f64,
    pub motion: Motion,
    pub hits: Vec<(usize, f64)>,
}
#[derive(Clone)]
pub struct State<'a> {
    pub punchlines: usize,
    pub aha_at: Option<f64>,
    pub(crate) aha_period: f64,
    pub(crate) negative_event: bool,
    // Extra turns do not replace the actor's pending natural turn or advance AV.
    pub(crate) pending_turns: std::collections::VecDeque<(usize, usize, usize)>,
    pub(crate) extra_turn: Option<(Option<usize>, usize, usize)>,
    pub job: &'a Job,
    pub allies: Vec<Ally>,
    pub enemies: Vec<Enemy>,
    pub wave: usize,
    pub spawned: usize,
    history: Vec<(usize, usize)>,
    serial: usize,
    pub active: Option<usize>,
    pub sp: i32,
    pub av: f64,
    pub wave_av: f64,
    pub rounds: usize,
    pub stacks: u32,
    pub rng: u32,
    pub damage: f64,
    pub(crate) true_damage: f64,
    pub debt_loss: f64,
    pub strife: Option<Strife>,
    pub recoil: f64,
    pub summon_damage: f64,
    pub summon_debt: f64,
    pub summon_recoil: f64,
    pub enemy_heal: f64,
    pub charge: usize,
    pub crossings: usize,
    pub kills: usize,
    pub jokes: usize,
    pub cause: Action,
    pub breaks: usize,
    pub line: Vec<Choice>,
    pub end: End,
    pub record: bool,
    pub log: Vec<Note>,
    pub changes: Vec<EffectChange>,
    pub resources: Vec<ResourceChange>,
    pub(crate) impacts: Vec<(usize, f64)>,
}
impl<'a> State<'a> {
    pub(crate) fn new(job: &'a Job) -> Self {
        let allies = job
            .team
            .iter()
            .map(|u| {
                let mut a = Ally {
                    hp: u.hp,
                    energy: (u.cap / 2. + u.start).min(u.cap),
                    dist: GAUGE,
                    moon: -1,
                    follow_ready: true,
                    extra_speed: u.passive,
                    ..Default::default()
                };
                if job.model == 1 {
                    a.charge = usize::from(u.kit == Kit::Follow);
                } else if let Some(r) = &u.resource {
                    if r.charge {
                        a.charge = r.initial as usize;
                    } else {
                        a.meter = r.initial as usize;
                    }
                    if r.clock.is_some() {
                        a.summon = GAUGE;
                    }
                }
                a
            })
            .collect();
        let mut s = Self {
            job,
            allies,
            enemies: Vec::with_capacity(5),
            wave: 0,
            spawned: 0,
            history: vec![],
            serial: 0,
            active: None,
            sp: job.sp,
            av: 0.,
            wave_av: 0.,
            rounds: 0,
            stacks: 0,
            rng: job.seed,
            damage: 0.,
            true_damage: 0.,
            debt_loss: 0.,
            strife: None,
            recoil: 0.,
            summon_damage: 0.,
            summon_debt: 0.,
            summon_recoil: 0.,
            enemy_heal: 0.,
            charge: 0,
            crossings: 0,
            kills: 0,
            jokes: 0,
            cause: Action::Wait,
            breaks: 0,
            line: vec![],
            end: End::Playing,
            punchlines: 0,
            aha_at: None,
            aha_period: 0.,
            negative_event: false,
            pending_turns: Default::default(),
            extra_turn: None,
            record: true,
            log: vec![],
            changes: vec![],
            resources: vec![],
            impacts: vec![],
        };
        s.enter_wave();
        if job.model >= 2 {
            s.setup();
            if job.model >= 3 {
                s.expanded_setup();
                if job.model == 4 {
                    s.rule_setup();
                    for i in 0..s.allies.len() {
                        if job.team[i].kit == Kit::Rules(Rule::Rainbow) {
                            s.allies[i].hp = s.max_hp(i);
                        }
                    }
                }
            }
        }
        if job.maze && job.rounds == 0 {
            s.end = End::Exhausted;
        } else {
            s.advance();
        }
        s
    }
    pub fn fork(&self) -> Self {
        let mut branch = self.clone();
        branch.record = false;
        branch.log.clear();
        branch.changes.clear();
        branch.resources.clear();
        branch
    }
    pub(crate) fn note(&mut self, motion: Motion, amount: f64) {
        if self.record {
            let hits = if matches!(motion, Motion::Player(..) | Motion::Follow(..)) {
                std::mem::take(&mut self.impacts)
            } else {
                vec![]
            };
            self.log.push(Note {
                wave: self.wave,
                av: self.av,
                sp: self.sp,
                step: self.line.len(),
                amount,
                motion,
                hits,
            });
        }
    }
    pub(crate) fn random(&mut self) -> f64 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(self.rng) / 4294967296.
    }
    pub fn historical(&self, serial: usize) -> &'a Monster {
        let (wave, index) = self.history[serial - 1];
        self.job.waves[wave].combatant(index)
    }
    pub fn monster(&self, k: usize) -> &'a Monster {
        self.job.waves[self.wave].combatant(self.enemies[k].index)
    }
    pub fn living(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.allies.len()).filter(|&i| self.allies[i].hp > 0.)
    }
    pub fn ready(&self, i: usize) -> bool {
        if self.singing(i) {
            return false;
        }
        self.allies[i].hp > 0.
            && self.allies[i].energy >= self.ultimate_cost(i) - 1e-8
            && !self.ult_locked(i)
    }
    pub fn sp_cap(&self) -> i32 {
        let team = &self.job.team;
        let cap = Job::sp_cap(team);
        if self.job.model == 4 && !self.living().any(|i| team[i].card == 23053) {
            cap - Job::stream_cap(team)
        } else {
            cap
        }
    }
    pub fn max_hp(&self, i: usize) -> f64 {
        self.job.team[i].hp
            + self.allies[i].fx.get(Fx::Survive)
            + if self.job.team[i].kit == Kit::Rules(Rule::Rainbow)
                && self.speed(i) > self.job.team[i].trace[2][0]
            {
                self.job.team[i].base_hp * self.job.team[i].trace[2][1]
            } else {
                0.
            }
            + if self.allies[i].runtime.hero {
                self.job.team[i].base_hp * self.job.team[i].suit()[0]
            } else {
                0.
            }
    }
    pub(crate) fn gain(&mut self, i: usize, n: f64) {
        let u = &self.job.team[i];
        let a = &mut self.allies[i];
        if u.special() {
            return;
        }
        let glory = self
            .strife
            .as_ref()
            .map_or(0., |r| f64::from(r.glory[i]) * 0.1);
        let regen = u.regen
            + glory
            + if self.job.model == 4 && u.card == 23054 && a.fx.get(Fx::Lucky) > 0. {
                u.cp[4]
            } else {
                0.
            }
            + if self.job.model == 4 && u.card == 23058 {
                ((u.cap - u.cp[4]).max(0.).min(u.cp[6]) / 10.).floor() * u.cp[5]
            } else {
                0.
            }
            + a.regen
            + if u.kit == Kit::Haste && u.rank >= 4 && a.meter >= 2 {
                0.15
            } else {
                0.
            };
        let old = a.energy;
        a.energy = u.cap.min(a.energy + n * regen);
        if self.job.model == 4 {
            self.energy_event(i, old);
        }
    }
    pub fn choices(&self) -> Vec<Choice> {
        use Action::*;
        let mut out = vec![];
        if self.end != End::Playing {
            return out;
        }
        if self.choosing_rival() {
            return self
                .living()
                .map(|i| Choice {
                    actor: i,
                    action: Rival,
                    target: i,
                    serial: 0,
                    boost: 0,
                })
                .collect();
        }
        let mut add = |actor: usize, action: Action, boost: u8| {
            let shape = self.job.team[actor].shapes[action as usize];
            let mut push = |target, serial| {
                out.push(Choice {
                    actor,
                    action,
                    target,
                    serial,
                    boost,
                })
            };
            match shape {
                Shape::Team | Shape::All => push(usize::MAX, 0),
                Shape::Other | Shape::Ally => {
                    for i in self.living() {
                        if shape != Shape::Other || i != actor {
                            push(i, 0);
                        }
                    }
                }
                _ => {
                    let all = (0..self.enemies.len()).all(|k| self.monster(k).proxy);
                    for (k, e) in self.enemies.iter().enumerate() {
                        if all || !self.monster(k).proxy {
                            push(k, e.serial);
                        }
                    }
                }
            }
        };
        if let Some(i) = self.active {
            add(i, Basic, 0);
            if self.job.team[i].kit == Kit::Dragon {
                for n in 1..=(self.sp as usize + self.allies[i].meter).min(3) {
                    add(i, Basic, n as u8);
                }
            } else if self.sp >= self.cost(i, Skill) && self.skill_available(i) {
                add(i, Skill, 0);
            }
        }
        for i in self.living() {
            if self.ready(i) {
                add(i, Ult, 0);
            }
        }
        if self.active.is_none() {
            out.push(Choice {
                actor: 0,
                action: Wait,
                target: 0,
                serial: 0,
                boost: 0,
            });
        }
        out
    }
    pub fn play(&mut self, cmd: &str) -> Result<(), Failure> {
        if self.line.len() >= 640 {
            return Err(Failure::Illegal);
        }
        let c = self
            .choices()
            .into_iter()
            .find(|c| c.text(self.job) == cmd)
            .ok_or(Failure::Illegal)?;
        self.step(c);
        Ok(())
    }
    fn enter_wave(&mut self) {
        self.spawned = 0;
        let wave = &self.job.waves[self.wave];
        self.strife = wave
            .conquest
            .as_ref()
            .map(|_| Strife::new(self.av + GAUGE / wave.group[0].speed));
        if self.job.maze {
            // A wave-ending ultimate may interrupt a pending extra turn. Do not
            // orphan its temporary credit or turn it into a natural action.
            if let Some((resume, _, _)) = &mut self.extra_turn {
                *resume = None;
            } else {
                self.active = None;
            }
            self.wave_av = 0.;
            self.stacks = 0;
            for (a, u) in self.allies.iter_mut().zip(&self.job.team) {
                a.dist = GAUGE;
                if u.resource.as_ref().is_some_and(|r| r.clock.is_some()) {
                    a.summon = GAUGE;
                }
            }
        }
        self.fill();
        if self.job.model == 4 {
            for i in self.living().collect::<Vec<_>>() {
                let u = &self.job.team[i];
                if u.card == 23054 && !u.special() {
                    self.allies[i].energy = (self.allies[i].energy + u.cp[5]).min(u.cap);
                }
            }
        }
        self.note(Motion::Wave(self.enemies.len()), 0.);
    }
    fn fill(&mut self) {
        let wave = &self.job.waves[self.wave];
        while self.enemies.len() < wave.field && self.spawned < wave.group.len() {
            self.spawn(self.spawned, None);
            self.spawned += 1;
        }
    }
    pub(crate) fn spawn(&mut self, index: usize, captive: Option<usize>) {
        let m = self.job.waves[self.wave].combatant(index);
        self.serial += 1;
        self.history.push((self.wave, index));
        let debt = self.debt_on_entry(0., m.bars[0]);
        self.debt_loss += debt;
        if index == self.job.waves[self.wave].group.len() {
            self.summon_debt += debt;
        }
        self.enemies.push(Enemy {
            index,
            captive,
            owner_serial: None,
            plating: m.script.layers(),
            feast: None,
            moves: 0,
            invasion: Invasion::default(),
            serial: self.serial,
            phase: 0,
            hp: m.bars[0] - debt,
            elation_debt: debt,
            tough: m.tough,
            dist: if m.proxy {
                f64::INFINITY
            } else if m.script == EnemyScript::Rocker {
                GAUGE * 0.25
            } else {
                GAUGE
            },
            fx: Effects::default(),
            crossed: false,
            extended: false,
            floating: debt > 0.,
        });
    }
    pub(crate) fn deal_true(&mut self, k: usize, amount: f64, actor: usize) {
        let hit = self.deal(k, amount, Some(actor));
        self.true_damage += hit;
    }
    pub(crate) fn enemy_loss(&mut self, k: usize, amount: f64) -> f64 {
        let m = self.monster(k);
        let debt = self.debt_parameters();
        let e = &mut self.enemies[k];
        if e.hp <= 0. {
            return 0.;
        }
        let hit = e.hp.min(amount.max(0.));
        e.hp -= hit;
        if m.script == EnemyScript::Swarm && e.invasion.rival.is_some() {
            e.invasion.regen = (e.invasion.regen + hit * 0.1).min(m.bars[e.phase] * 0.1);
        }
        if let Some((rate, cap, _, _)) = debt {
            e.elation_debt = (e.elation_debt + hit * rate).min(m.bars[e.phase] * cap);
        }
        e.floating = true;
        if !e.crossed && e.hp <= m.bars[e.phase] / 2. {
            e.crossed = true;
            self.crossings += 1;
        }
        hit
    }
    pub(crate) fn deal(&mut self, k: usize, amount: f64, actor: Option<usize>) -> f64 {
        if self.enemies[k].hp <= 0. {
            return 0.;
        }
        let hit = self.enemy_loss(k, amount);
        let m = self.monster(k);
        let e = &self.enemies[k];
        if e.index == self.job.waves[self.wave].group.len() {
            self.summon_damage += hit;
        }
        self.damage += hit;
        if self.record && hit > 0. && actor.is_some() {
            if let Some((_, v)) = self.impacts.iter_mut().find(|x| x.0 == e.serial) {
                *v += hit;
            } else {
                self.impacts.push((e.serial, hit));
            }
        }
        if let Some(i) = actor {
            self.allies[i].damage += hit;
            if e.hp <= 0. {
                let last = e.phase + 1 == m.bars.len();
                self.gain(i, 10.);
                if self.job.field == 4 {
                    self.allies[i].dist = (self.allies[i].dist - GAUGE * self.job.bonus[1]).max(0.);
                }
                if self.job.model >= 2 && last {
                    self.react(i, true);
                }
            }
        }
        hit
    }
    pub(crate) fn settle(&mut self) {
        if self.job.model == 4 {
            self.settle_heat();
            self.conquest_deaths();
            self.invasion_deaths();
        }
        let w = &self.job.waves[self.wave];
        let mut dead = 0;
        let mut strife_transition = false;
        for k in 0..self.enemies.len() {
            if self.enemies[k].hp > 0. {
                continue;
            }
            let m = self.monster(k);
            strife_transition |= self.strife.is_some() && self.enemies[k].captive.is_none();
            let phase = self.enemies[k].phase + 1;
            if phase < m.bars.len() {
                self.clear_effects(E(k), Change::Phase);
                let debt = self.debt_on_entry(self.enemies[k].elation_debt, m.bars[phase]);
                self.debt_loss += debt;
                let e = &mut self.enemies[k];
                e.phase = phase;
                e.elation_debt = debt;
                e.hp = m.bars[phase] - debt;
                e.tough = m.tough;
                e.floating = debt > 0.;
                e.crossed = false;
                e.extended = false;
                e.dist = GAUGE;
                let serial = e.serial;
                self.note(Motion::Phase(serial, phase + 1), 0.);
            } else {
                self.clear_effects(E(k), Change::Depart);
                self.kills += 1;
                dead += 1;
            }
        }
        if dead > 0 {
            if let Some(k) = self.enemies.iter().position(|e| Some(e.index) == w.leader) {
                if self.enemies[k].hp > 0. {
                    let m = self.monster(k);
                    let mut amount = m.bars[0] * dead as f64 / (w.group.len() - 1).max(1) as f64;
                    if m.proxy
                        && self.spawned == w.group.len()
                        && !self
                            .enemies
                            .iter()
                            .enumerate()
                            .any(|(j, e)| j != k && e.hp > 0.)
                    {
                        amount = self.enemies[k].hp;
                    }
                    let hit = self.deal(k, amount, None);
                    self.note(Motion::Link, hit);
                    if self.enemies[k].hp <= 0. {
                        self.kills += 1;
                    }
                }
                if self.enemies[k].hp <= 0. {
                    for j in 0..self.enemies.len() {
                        self.clear_effects(E(j), Change::Depart);
                    }
                    self.enemies.clear();
                    self.spawned = w.group.len();
                }
            }
        }
        self.enemies.retain(|e| e.hp > 0.);
        if dead > 0 && w.reinforcement.is_some() {
            self.dismiss_orphans();
        }
        if strife_transition {
            self.transition_strife();
        }
        if self.job.story_event {
            self.jokes += dead;
        }
        if self.job.model >= 2 && dead > 0 {
            for (i, u) in self.job.team.iter().enumerate() {
                if self.allies[i].hp <= 0. {
                    continue;
                }
                if u.kit == Kit::Shred && u.rank >= 1 {
                    self.gain(i, 5. * dead as f64);
                }
                if let Some(x) = u.set(313) {
                    self.allies[i].cd = (x[1] * x[2]).min(self.allies[i].cd + x[2] * dead as f64);
                }
            }
        }
        self.fill();
        if self.enemies.is_empty() {
            if self.wave + 1 == self.job.waves.len() {
                self.end = End::Win;
                self.active = None;
            } else {
                self.wave += 1;
                self.enter_wave();
            }
        }
        if self.job.model == 4 {
            self.sp = self.sp.min(self.sp_cap());
        }
        if self.job.model == 4 && self.end == End::Playing {
            self.transfer_crimson();
        }
        if self.job.model >= 2 {
            self.refresh();
        }
        self.sync_aha_clock();
    }
    fn enemy_turn(&mut self, k: usize) {
        if self.job.model == 4 {
            self.reset_credit();
        }
        self.crossings = 0;
        let serial = self.enemies[k].serial;
        self.enemies[k].fx.begin();
        for key in [
            Fx::Dot,
            Fx::Shock,
            Fx::Burn,
            Fx::Web,
            Fx::Ember,
            Fx::Spark,
            Fx::Shear,
            Fx::Bleed,
            Fx::Arcane,
            Fx::Ash,
            Fx::Tide,
        ] {
            if let Some(e) = self.trigger(E(k), key) {
                let hit = self.deal(
                    k,
                    if self.job.model == 4 {
                        self.dot_tick(k, e)
                    } else {
                        e.value
                    },
                    None,
                );
                self.note(Motion::Dot(serial, e.source, key), hit);
                if self.job.model == 4 {
                    self.allies[e.source].damage += hit;
                }
            }
        }
        if self.enemies[k].hp > 0. {
            let m = self.monster(k);
            if self.job.model >= 2
                && self.enemies[k].tough == 0.
                && !self.enemies[k].extended
                && self.enemies[k].fx.get(Fx::Plum) != 0.
            {
                let src = self.enemies[k].fx.source(Fx::Plum);
                let p = &self.job.team[src].params[2];
                self.enemies[k].extended = true;
                self.enemies[k].dist = GAUGE * (p[2] * self.break_bonus(src) + p[3]);
                self.trigger(E(k), Fx::Plum);
                self.enemies[k].fx.items.retain(|e| e.key != Fx::Plum);
                self.ice_break(src, k, p[4]);
                self.note(Motion::Plum, 0.);
                self.settle();
                return;
            }
            if self.enemies[k].invasion.sleep > 0 {
                self.enemies[k].invasion.sleep -= 1;
                self.enemies[k].dist = GAUGE;
                self.tick(E(k));
                self.settle();
                return;
            }
            self.enemies[k].invasion.collapsed = false;
            self.enemies[k].invasion.haste = self.enemies[k].invasion.haste.saturating_sub(1);
            if self.enemies[k].tough == 0. && m.tough > 0. {
                self.enemies[k].tough = m.tough;
                self.enemies[k].extended = false;
                self.note(Motion::Recover(serial), 0.);
            }
            if self.job.model == 4 && self.frozen(k) {
                self.tick(E(k));
                self.settle();
                return;
            }
            if (self.strife.is_some() && self.strife_turn(k)) || self.scripted_turn(k) {
                self.enemies[k].invasion.exposed =
                    self.enemies[k].invasion.exposed.saturating_sub(1);
                self.tick(E(k));
                if self.living().next().is_none() {
                    self.end = End::Loss;
                } else {
                    self.settle();
                }
                return;
            }
            let mut roll = self.random() * search::sum(self.living().map(|j| self.threat(j)));
            let mut target = 0;
            for j in self.living() {
                target = j;
                roll -= self.threat(j);
                if roll <= 0. {
                    break;
                }
            }
            let guarded = self.allies[target].fx.get(Fx::Barrier) > 0.;
            let hit = if self.job.model == 4 {
                self.receive(
                    target,
                    self.incoming(m, target) * (1. - self.enemies[k].fx.get(Fx::Endurance)),
                )
            } else {
                let hit = self.allies[target].hp.min(self.incoming(m, target));
                self.allies[target].hp -= hit;
                hit
            };
            if self.allies[target].hp > 0. {
                self.gain(target, 10.);
                if self.job.model >= 2 {
                    self.react(target, false);
                }
            }
            self.note(Motion::Enemy(serial, target), hit);
            // Schedule the next turn before reactive attacks add break delay.
            self.enemies[k].dist = GAUGE;
            if self.job.model == 4 {
                self.counter(k, target, guarded, hit);
                self.drain_rescue();
            }
            if self.job.model >= 3 && hit > 0. {
                if self.allies[target].hp <= 0. {
                    self.expanded_depart(target);
                }
                self.rescue();
            }
            self.tick(E(k));
        }
        if self.living().next().is_none() {
            self.end = End::Loss;
        } else {
            self.settle();
        }
    }
    fn boundary(&mut self) {
        self.rounds += 1;
        if self.job.zero || self.rounds >= self.job.rounds {
            self.end = End::Timeout;
            return;
        }
        self.crossings = 0;
        for _ in 0..self.stacks {
            let count = self.enemies.iter().filter(|e| e.hp > 0.).count();
            if count == 0 {
                break;
            }
            let pick = (self.random() * count as f64) as usize;
            let k = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, e)| e.hp > 0.)
                .nth(pick)
                .unwrap()
                .0;
            let floating = self.enemies[k].floating || self.job.turbulence == 0.;
            self.deal(k, self.job.turbulence, None);
            self.enemies[k].floating = floating;
        }
        if self.stacks != 0 {
            self.note(Motion::Field(self.stacks), 0.);
        }
        self.stacks = 0;
        self.settle();
    }
    fn advance(&mut self) {
        enum Next {
            Player(usize),
            Lance,
            Foe(usize),
            Summon(usize),
            Timer(usize),
            Companion(usize),
            Aha,
        }
        while self.end == End::Playing && self.active.is_none() {
            if self.choosing_rival() {
                return;
            }
            if self.next_extra_turn() {
                return;
            }
            let mut dt = f64::INFINITY;
            let mut next = Next::Player(0);
            let mut speeds = [0.; 4];
            let mut foes = [0.; 5];
            let mut clocks = [0.; 4];
            // Strict comparisons preserve slot order, then entity category on ties.
            for i in self.living() {
                if self.singing(i) || (self.job.model == 4 && self.paused(i)) {
                    continue;
                }
                speeds[i] = self.speed(i);
                let eta = self.allies[i].dist / speeds[i];
                if eta < dt {
                    dt = eta;
                    next = Next::Player(i);
                }
            }
            for (k, e) in self.enemies.iter().enumerate() {
                foes[k] = self.enemy_speed(k);
                if foes[k] > 0. && e.dist / foes[k] < dt {
                    dt = e.dist / foes[k];
                    next = Next::Foe(k);
                }
            }
            for i in self.living() {
                let a = &self.allies[i];
                if let Some(v) = self.job.team[i]
                    .resource
                    .as_ref()
                    .and_then(|r| r.speed(a.meter))
                {
                    clocks[i] = v;
                    if a.summon / v < dt {
                        dt = a.summon / v;
                        next = Next::Summon(i);
                    }
                }
            }
            if self.job.model == 4 {
                for i in self.living() {
                    let r = &self.allies[i].runtime;
                    if let Some(at) = r.deadline {
                        if at - self.av < dt {
                            dt = at - self.av;
                            next = Next::Timer(i);
                        }
                    }
                    if let Some(at) = r.clock {
                        if at - self.av < dt {
                            dt = at - self.av;
                            next = Next::Companion(i);
                        }
                    }
                }
                if let Some(at) = self.aha_at {
                    if at - self.av < dt {
                        dt = at - self.av;
                        next = Next::Aha;
                    }
                }
            }
            if let Some(r) = &self.strife {
                if r.lance_at - self.av < dt {
                    dt = r.lance_at - self.av;
                    next = Next::Lance;
                }
            }
            let edge = if self.job.maze {
                let cycles = if self.wave_av < 150. - 1e-8 {
                    0.
                } else {
                    1. + ((self.wave_av - 150. + 1e-8) / 100.).floor()
                };
                150. + 100. * cycles - self.wave_av
            } else if self.job.boss {
                2000. - self.av
            } else {
                450. - self.av
            };
            let boundary = dt >= edge - 1e-8;
            dt = if boundary { edge } else { dt }.max(0.);
            self.av += dt;
            self.wave_av += dt;
            for (i, a) in self.allies.iter_mut().enumerate() {
                if a.hp > 0. {
                    a.dist = (a.dist - speeds[i] * dt).max(0.);
                    a.summon = (a.summon - clocks[i] * dt).max(0.);
                }
            }
            for (k, e) in self.enemies.iter_mut().enumerate() {
                e.dist = (e.dist - foes[k] * dt).max(0.);
            }
            if boundary {
                if self.job.maze {
                    self.boundary();
                } else {
                    self.end = End::Timeout;
                }
            } else {
                match next {
                    Next::Timer(i) => self.automatic(Some(i), true),
                    Next::Companion(i) => self.automatic(Some(i), false),
                    Next::Aha => self.automatic(None, false),
                    Next::Lance => self.lance_turn(),
                    Next::Foe(k) => self.enemy_turn(k),
                    Next::Summon(i) => match self.job.team[i].kit {
                        Kit::Chorus => self.end_concerto(i),
                        Kit::Incense => {
                            self.fuyuan(i, true);
                            self.settle();
                        }
                        _ => self.lord(i),
                    },
                    Next::Player(i) => {
                        if self.allies[i].wind_turns > 0 {
                            self.wind_tick(i);
                            if self.allies[i].hp <= 0. {
                                if self.living().next().is_none() {
                                    self.end = End::Loss;
                                    return;
                                }
                                continue;
                            }
                        }
                        self.active = Some(i);
                        self.allies[i].cooldown = (self.allies[i].cooldown - 1.).max(0.);
                        if self.job.model >= 2 {
                            self.turn(i);
                            if self.job.model >= 3 {
                                self.expanded_start(i);
                                if self.job.model == 4 {
                                    self.rule_turn(i);
                                }
                            }
                        }
                        for key in [Fx::Rain, Fx::SoulRain] {
                            if let Some(e) = self.trigger(A(i), key) {
                                let u = &self.job.team[e.source];
                                let mut amount = e.value;
                                if self.job.model >= 2
                                    && u.kit == Kit::Medic
                                    && self.allies[i].fx.get(Fx::Survive) > 0.
                                {
                                    amount += u.hp * u.params[3][3] + u.params[3][4];
                                }
                                let healed = self.heal(e.source, i, amount, None);
                                self.note(Motion::Heal(i), healed);
                            }
                        }
                        self.sync_aha_clock();
                        return;
                    }
                }
            }
            self.sync_aha_clock();
            if self.choosing_rival() || self.living().any(|i| self.ready(i)) {
                return;
            }
        }
    }
    pub fn progress(&self) -> f64 {
        if self.end == End::Win {
            return 1.;
        }
        let w = &self.job.waves[self.wave];
        let mut missing = search::mixed_sum(
            self.enemies
                .iter()
                .filter(|e| e.index < w.group.len())
                .map(|e| {
                    (
                        e.hp + w.group[e.index].bars[e.phase + 1..].iter().sum::<f64>(),
                        e.floating,
                    )
                }),
        );
        missing += w.group[self.spawned..]
            .iter()
            .flat_map(|m| &m.bars)
            .sum::<f64>();
        (self.wave as f64 + (1. - missing / w.hp).max(0.)) / self.job.waves.len() as f64
    }
    pub fn score(&self) -> Option<i32> {
        if self.job.maze || self.job.single {
            return None;
        }
        Some(if self.job.boss {
            if self.end == End::Win {
                2000 + (2000 - self.av as i32).max(0)
            } else {
                (2000. * self.progress()) as i32
            }
        } else if self.end == End::Win {
            40000
        } else {
            let part = self.progress() * self.job.waves.len() as f64 - self.wave as f64;
            (10000. * self.wave as f64 + part * if self.wave == 2 { 20000. } else { 10000. }) as i32
        })
    }
    pub(crate) fn resume(&mut self) {
        self.advance();
    }
}
