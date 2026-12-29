//! Opt-in, deterministic base kits. See MODEL4-NOTICES.txt. Skill rows are
//! compiled by the content layer; no external scripts or IDs at runtime.
use super::*;
use Action::*;
use Fx::*;
use Kit::Rules as R;
use Rule::*;
use Subject::{Ally as A, Enemy as E};
mod actions;
mod awards;
mod clocks;
mod elation;
mod ensemble;
mod equipment;
mod modifiers;
mod protection;
mod reactions;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    IceShield,
    Gravity,
    Detonate,
    Implant,
    BloodPrice,
    Resonance,
    Circuit,
    Fortress,
    Retaliate,
    WindShear,
    Fist,
    Account,
    Tiles,
    Abyss,
    Hellscape,
    Bow,
    Matrix,
    Soulsteel,
    Firekiss,
    Invigorate,
    Syzygy,
    Karma,
    Burden,
    Ashen,
    Aureus,
    Parry,
    Prey,
    Master,
    Fox,
    Besotted,
    Beauty,
    Wager,
    Deduction,
    Arcana,
    Crimson,
    Combustion,
    Porter,
    Beatified,
    Debt,
    Duel,
    Sealform,
    Dance,
    Interpret,
    Weaver,
    Oracle,
    Vendetta,
    Sublime,
    Patron,
    Newbud,
    Coreflame,
    Rainbow,
    Ocean,
    Merit,
    Midnight,
    Comrade,
    Recollection,
    Stream,
    Fortune,
    Learning,
    Bait,
    Vixen,
    Highscore,
    Wrath,
    Gems,
    Treasury,
    Assist,
    Wish,
    Fever,
    Toast,
    Shark,
    Syncopation,
    Bat,
    Magma,
    Backup,
    Mem,
    Punchline,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Runtime {
    pub points: usize,
    pub phase: usize,
    pub bank: f64,
    pub charges: usize,
    pub partner: Option<usize>,
    pub marked: Option<usize>,
    pub cooldown: usize,
    pub clock: Option<f64>,
    pub deadline: Option<f64>,
    pub revived: bool,
    pub flags: u8,
    pub applause: usize,
    pub tiles: [u8; 3],
    pub healing_credit: [f64; 4],
    pub awards: Vec<(f64, usize)>,
    pub(crate) aging_batches: usize,
    pub(crate) converting: bool,
    pub(crate) overflow_award: f64,
    pub(crate) summer_speed: bool,
    pub(crate) heat_procs: usize,
    pub(crate) cheers: usize,
    pub loot_chance: f64,
    /// Completed boxes only: sword, bomb, beans; fixed is a subset.
    pub loot_rewards: [usize; 3],
    pub fixed_boxes: usize,
    pub(crate) first_prize_drawn: bool,
    pub(crate) accumulated_punch: usize,
    pub(crate) show_count: usize,
    pub(crate) performing: bool,
    pub(crate) aesthetics: bool,
    pub galaxy_basics: usize,
    pub(crate) ready_turn: usize,
    pub(crate) charged_wave: Option<usize>,
    pub(crate) paid: usize,
    pub(crate) paid_total: usize,
    pub(crate) broadcast: bool,
    pub(crate) blessing: bool,
    pub(crate) score_total: f64,
    pub(crate) extra_turns: usize,
    pub(crate) silver_cursor: usize,
    pub(crate) pearl_credit: usize,
    pub(crate) pearl_ready: bool,
    pub(crate) hero: bool,
    pub(crate) gate_cd: f64,
    pub(crate) rhythm: usize,
    pub(crate) pulse: bool,
    pub(crate) rain_triggered: bool,
    pub(crate) wish_credit: bool,
    pub(crate) pending_rescue: bool,
}
impl Unit {
    // The wildcard command also encodes caster-only transformations.
    pub(crate) fn self_only(&self, c: Choice) -> bool {
        (self.kit == R(Highscore) && c.action == Ult)
            || (self.shapes[c.action as usize] == Shape::Ally && c.target == c.actor)
    }
    pub fn special(&self) -> bool {
        matches!(
            self.kit,
            R(Aureus | Crimson | Coreflame | Recollection | Newbud | Highscore | Wish)
        )
    }
    pub fn gauge(&self) -> &'static str {
        match self.kit {
            R(Aureus) => "飞黄",
            R(Crimson) => "残梦",
            R(Coreflame) => "火种",
            R(Recollection) => "未来",
            R(Newbud) => "新蕊",
            R(Highscore) => "隐藏分",
            R(Wish) => "愿力",
            _ => "能量",
        }
    }
}
impl State<'_> {
    pub(crate) fn ultimate_cost(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        match u.kit {
            R(Beauty) if self.allies[i].energy < u.cap => u.params[2][1],
            R(Parry) => u.params[2][7],
            R(Aureus) => u.params[3][2],
            R(Recollection) => u.params[2][3],
            R(Wrath) => u.cap - u.trace[0][1],
            R(Vixen) => u.params[3][2],
            R(Wish | Highscore) => u.params[2][0],
            _ => u.cap,
        }
    }
    pub(crate) fn ult_locked(&self, i: usize) -> bool {
        let u = &self.job.team[i];
        let r = &self.allies[i].runtime;
        if self.job.model == 4 && (self.extra_turn.is_some() || self.paused(i)) {
            return true;
        }
        (u.shapes[2] == Shape::Other && self.living().count() == 1)
            || match u.kit {
                R(Combustion | Weaver) => r.deadline.is_some(),
                R(Newbud) => r.clock.is_some(),
                R(Coreflame | Highscore) => r.phase > 0,
                R(Recollection) => r.phase == 0 && self.allies[i].energy < u.params[2][1],
                _ => false,
            }
    }
    pub fn skill_available(&self, i: usize) -> bool {
        let r = &self.allies[i].runtime;
        match self.job.team[i].kit {
            R(Hellscape | Duel | Sealform | Highscore | Tiles | Recollection | Master) => {
                r.phase == 0
            }
            R(Stream) => r.phase < 20,
            R(Prey) => r.points == 0,
            _ => true,
        }
    }
    pub fn cost(&self, i: usize, act: Action) -> i32 {
        let r = &self.allies[i].runtime;
        match (self.job.team[i].kit, act) {
            (R(Circuit), Skill) => 2,
            (R(Gems), Skill)
                if r.points >= self.job.team[i].params[3][4] as usize || self.sp >= 7 =>
            {
                (self.sp - 2).max(0)
            }
            (R(BloodPrice | Vendetta | Newbud | Midnight | Wrath | Treasury), Skill) => 0,
            (R(Syzygy | Coreflame), Skill) if r.phase > 0 => 0,
            (R(Stream), Skill) if r.charges > 0 => 0,
            (R(Hellscape | Duel | Sealform | Tiles | Master | Highscore), Basic) if r.phase > 0 => {
                0
            }
            (_, Skill) => 1,
            (_, Basic) => -1,
            _ => 0,
        }
    }
    pub(crate) fn action_energy(&self, i: usize, act: Action) -> f64 {
        match (self.job.team[i].kit, act) {
            (R(Fortune | Sublime), Basic) => 30.,
            (R(Syncopation), Basic) if self.allies[i].runtime.phase > 0 => 40.,
            (R(Learning), Basic) if self.allies[i].runtime.charges > 0 => 30.,
            (R(Tiles | Hellscape | Duel | Stream | Combustion), Skill) => 0.,
            (R(Weaver), Skill) => 20.,
            (R(Syzygy), Skill) if self.allies[i].runtime.phase > 0 => 20.,
            (R(Hellscape), Basic) if self.allies[i].runtime.phase > 0 => 30.,
            _ => [20., 30., 5.][act as usize],
        }
    }
    fn flat_gain(&mut self, i: usize, n: f64) {
        let u = &self.job.team[i];
        self.allies[i].energy = (self.allies[i].energy + n).clamp(0., u.cap);
    }
    fn refund(&mut self, n: i32) {
        self.sp = (self.sp + n).min(self.sp_cap());
    }
    fn team_fx(&mut self, i: usize, key: Fx, value: f64, turns: f64) {
        for j in self.living().collect::<Vec<_>>() {
            self.apply(A(j), key, value, turns, i, Cause::Action(self.cause));
        }
    }
    fn team_heal(&mut self, i: usize, amount: f64) {
        for j in self.living().collect::<Vec<_>>() {
            self.heal(i, j, amount, Some(self.cause));
        }
    }
    fn shield(&mut self, i: usize, j: usize, n: f64, turns: f64, mult: f64) {
        let old = self.allies[j].fx.find(Barrier);
        let v = match old {
            Some(e) if e.source == i => (e.value + n).min(n * mult),
            Some(e) => e.value.max(n),
            None => n,
        };
        if old.is_none_or(|e| e.source == i || e.value <= n) {
            self.apply(A(j), Barrier, v, turns, i, Cause::Action(self.cause));
            if i != j {
                self.support_credit(i, j);
            }
        }
    }
    fn team_shield(&mut self, i: usize, n: f64, turns: f64, mult: f64) {
        for j in self.living().collect::<Vec<_>>() {
            self.shield(i, j, n, turns, mult);
        }
    }
    fn group(&self) -> Vec<usize> {
        (0..self.enemies.len())
            .filter(|&k| !self.monster(k).proxy && self.enemies[k].hp > 0.)
            .collect()
    }
    fn primary(&self) -> Option<usize> {
        self.group()
            .into_iter()
            .max_by(|&a, &b| self.enemies[a].hp.total_cmp(&self.enemies[b].hp))
    }
    fn marked(&self, i: usize) -> Option<usize> {
        let serial = self.allies[i].runtime.marked?;
        self.enemies
            .iter()
            .position(|e| e.hp > 0. && e.serial == serial)
    }
    fn mark(&mut self, i: usize, k: usize) {
        self.allies[i].runtime.marked = Some(self.enemies[k].serial);
    }
    fn chance(&mut self, i: usize, k: usize, base: f64) -> bool {
        let resist = (self.monster(k).resist - self.enemies[k].fx.get(EffectResDown)).max(0.);
        self.random() < base * self.job.team[i].hit * (1. - resist)
    }
    fn blast(&mut self, i: usize, k: usize, main: f64, side: f64, cut: f64, act: Action) {
        let g = self.group();
        let Some(pos) = g.iter().position(|&n| n == k) else {
            return;
        };
        for (idx, j) in g.into_iter().enumerate() {
            if idx == pos {
                self.strike(i, j, main, cut, act);
            } else if pos.abs_diff(idx) == 1 && side > 0. {
                self.strike(i, j, side, cut * 0.5, act);
            }
        }
    }
    fn aoe(&mut self, i: usize, ratio: f64, cut: f64, act: Action) {
        for k in self.group() {
            self.strike(i, k, ratio, cut, act);
        }
    }
    fn bounce(&mut self, i: usize, n: usize, ratio: f64, cut: f64, act: Action) {
        for _ in 0..n.min(100) {
            let g = self.group();
            if g.is_empty() {
                break;
            }
            let k = g[(self.random() * g.len() as f64) as usize];
            self.strike(i, k, ratio, cut, act);
        }
    }
    fn hp_scale(&self, i: usize) -> f64 {
        self.max_hp(i) / self.atk(i)
    }
    fn follow(&mut self, i: usize, attack: impl FnOnce(&mut Self)) {
        if self.allies[i].hp <= 0. || self.group().is_empty() {
            return;
        }
        let parent = std::mem::take(&mut self.impacts);
        let mask = self.allies[i].attack_targets;
        let before = self.damage;
        let old = self.cause;
        self.cause = Follow;
        self.start_follow(i);
        attack(self);
        self.end_follow(i, before, 0);
        self.cause = old;
        self.allies[i].attack_targets = mask;
        self.impacts = parent;
    }
    pub(crate) fn rule_extras(&mut self, c: Choice) {
        let i = c.actor;
        let targets: Vec<_> = (0..self.enemies.len())
            .filter(|&k| self.allies[i].attack_targets & (1 << k) != 0)
            .collect();
        if let Some(&k) = targets.first() {
            for &j in &targets {
                if self.enemies[j].hp > 0. {
                    self.on_hit(
                        i,
                        j,
                        c.action,
                        self.job.team[i].hit * (1. - self.monster(j).resist),
                    );
                }
            }
            self.extras(
                i,
                if c.serial == 0 { k } else { c.target },
                &targets,
                c.action,
                &targets,
            );
        }
    }
    fn freeze(&mut self, i: usize, k: usize, p: f64, ratio: f64) {
        if self.enemies[k].captive.is_none() && self.chance(i, k, p) {
            self.apply(
                E(k),
                Frozen,
                self.dot(i, k, ratio),
                1.,
                i,
                Cause::Action(self.cause),
            );
        }
    }
    pub(crate) fn frozen(&mut self, k: usize) -> bool {
        if let Some(f) = self.trigger(E(k), Frozen) {
            self.enemies[k].dist = GAUGE * 0.5;
            let hit = self.deal(k, f.value * self.plating_factor(k), None);
            self.allies[f.source].damage += hit;
            self.note(Motion::Dot(self.enemies[k].serial, f.source, Frozen), hit);
            return true;
        }
        false
    }
    fn inflict(&mut self, i: usize, k: usize, key: Fx, ratio: f64, turns: f64, cap: f64) {
        let n = self.dot(i, k, ratio);
        let v = (self.enemies[k].fx.get(key) + n).min(n * cap);
        self.apply(E(k), key, v, turns, i, Cause::Action(self.cause));
    }
    pub(crate) fn dot_tick(&self, k: usize, e: Effect) -> f64 {
        let f = &self.enemies[k].fx;
        e.value
            * self.plating_factor(k)
            * (1.
                + f.get(DotAmp)
                + f.get(Vulnerable)
                + f.get(Exposed)
                + self.invasion_vulnerability(k))
    }
    fn detonate(&mut self, i: usize, k: usize, ratio: f64, only: Option<Fx>) {
        for key in [
            Dot, Shock, Burn, Web, Ember, Spark, Shear, Bleed, Arcane, Ash, Tide,
        ] {
            if only.is_some_and(|x| x != key) {
                continue;
            }
            if let Some(e) = self.trigger(E(k), key) {
                self.deal(k, self.dot_tick(k, e) * ratio, Some(i));
            }
        }
    }
    pub(crate) fn implanted(&self, k: usize, element: Element) -> bool {
        self.enemies[k].fx.get(Implanted) == (element as u8 + 1) as f64
    }
    fn implant(&mut self, i: usize, k: usize, element: Element, n: f64) {
        self.apply(
            E(k),
            Implanted,
            (element as u8 + 1) as f64,
            n,
            i,
            Cause::Action(self.cause),
        );
    }
    pub(crate) fn omni(&self, i: usize, act: Action) -> bool {
        match self.job.team[i].kit {
            R(Aureus | Crimson | Karma | Fox) => act == Ult,
            R(Sealform | Combustion) => self.allies[i].runtime.phase > 0,
            _ => false,
        }
    }
    pub(crate) fn rule_bonus(&self, i: usize, k: usize, act: Action) -> f64 {
        let a = &self.allies[i];
        let u = &self.job.team[i];
        let mut n = a.fx.get(Synergy) + a.fx.get(Fervor) + a.fx.get(Resonant);
        n += self.enemies[k].fx.get(Burdened);
        if act == Follow {
            n += self.enemies[k].fx.get(Oath);
        }
        match u.kit {
            R(BloodPrice) => n += u.params[3][0] * (1. - a.hp / self.max_hp(i)),
            R(Karma) => n += self.break_bonus(i).min(2.4),
            R(Hellscape) if a.runtime.phase > 0 => n += u.params[1][3],
            R(Resonance) if act == Skill => n += u.params[1][3] * a.runtime.points as f64,
            _ => (),
        }
        n
    }
    pub(crate) fn super_break(
        &mut self,
        i: usize,
        k: usize,
        cut: f64,
        mitigation: f64,
        weak: bool,
    ) {
        let e = &self.enemies[k];
        let broken = e.tough <= 0. && self.monster(k).tough > 0.;
        let mut coeff = 0.;
        if weak && e.tough > 0. {
            for j in self.living().collect::<Vec<_>>() {
                if self.job.team[j].kit == R(Karma) {
                    self.allies[j].runtime.points += if j == i {
                        (cut.min(e.tough) / 10.).ceil() as usize
                    } else {
                        1
                    };
                }
            }
        }
        if broken {
            coeff += self.allies[i].fx.get(SuperBreak);
            if self.job.team[i].kit == R(Combustion) && self.allies[i].runtime.phase > 0 {
                let be = self.break_bonus(i);
                let x = &self.job.team[i].trace[1];
                coeff += if be >= x[1] {
                    x[3]
                } else if be >= x[0] {
                    x[2]
                } else {
                    0.
                };
            }
        }
        for j in self.living() {
            let u = &self.job.team[j];
            if u.kit == R(Fox) && broken {
                coeff += u.params[3][0];
            }
            if u.kit == R(Dance) && self.allies[j].runtime.phase > 0 {
                coeff += u.params[3][0];
            }
        }
        if coeff > 0. {
            let dmg = 3767.5533 * cut / 10.
                * (1. + self.break_bonus(i))
                * mitigation
                * coeff
                * (1. + e.fx.get(Befog) + e.fx.get(BreakAmp));
            self.deal(k, dmg * self.direct_factor(i, k), Some(i));
        }
    }
}
