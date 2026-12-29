//! Opt-in model 3. Base skill trees only. Resource clocks belong to their owners.
use super::*;
use Action::*;
use Fx::*;
use Kit::{Chorus, Incense, Mask, Ward};
use Subject::{Ally as A, Enemy as E};
impl State<'_> {
    pub fn singing(&self, i: usize) -> bool {
        self.job.team[i].kit == Chorus && self.allies[i].hp > 0. && self.allies[i].meter != 0
    }
    pub(crate) fn expanded_setup(&mut self) {
        for (i, u) in self.job.team.iter().enumerate() {
            if u.kit == Chorus {
                self.pull(i, u.trace[0][0]);
            }
        }
    }
    pub(crate) fn extra_atk(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let mut value = self.allies[i].fx.get(WardAtk);
        if u.kit == Incense {
            let x = &u.trace[0];
            value += u.base_atk * (self.break_bonus(i) * x[0]).min(x[2]);
        }
        for j in self.living() {
            let v = &self.job.team[j];
            if self.singing(j) {
                value += self.allies[j].concerto_atk;
            }
            if v.kit == Mask {
                let x = &v.trace[2];
                value += u.base_atk * x[3];
                if u.element == Element::Quantum {
                    let n = self
                        .job
                        .team
                        .iter()
                        .filter(|a| a.element == Element::Quantum)
                        .count();
                    value += u.base_atk * x[n.min(3) - 1];
                }
            }
        }
        value
    }
    pub(crate) fn extra_cd(&self, i: usize) -> f64 {
        self.allies[i].fx.get(Dream)
            + self
                .living()
                .filter(|&j| self.job.team[j].kit == Chorus)
                .map(|j| self.job.team[j].params[3][0])
                .sum::<f64>()
    }
    pub(crate) fn expanded_bonus(&self, i: usize, act: Action) -> (f64, f64) {
        let f = &self.allies[i].fx;
        let mut dmg = f.get(Song);
        let mut cd = 0.;
        if let Some(trick) = f.find(Trick) {
            dmg += trick.value * (self.job.team[trick.source].params[3][1] + f.get(Cipher));
        }
        if act == Follow {
            for j in self.living().filter(|&j| self.singing(j)) {
                cd += self.job.team[j].trace[1][0];
            }
        }
        (dmg, cd)
    }
    pub(crate) fn spent_point(&mut self) {
        for (i, u) in self.job.team.iter().enumerate() {
            if u.kit != Mask || self.allies[i].hp <= 0. {
                continue;
            }
            let p = &u.params[3];
            for j in self.living().collect::<Vec<_>>() {
                let n = (self.allies[j].fx.get(Trick) + 1.).min(p[3]);
                self.apply(A(j), Trick, n, p[2], i, Cause::Talent);
            }
        }
    }
    pub(crate) fn expanded_depart(&mut self, i: usize) {
        if self.job.team[i].kit != Chorus {
            return;
        }
        // Song ticks on its source's turns, never on the recipient's turns.
        self.allies[i].concerto_atk = 0.;
        for j in 0..self.allies.len() {
            if self.allies[j].fx.find(Song).is_some_and(|e| e.source == i) {
                self.remove(A(j), Song, Change::Depart);
            }
        }
    }
    pub(crate) fn expanded_start(&mut self, i: usize) {
        if self.allies[i].dream_pending {
            self.remove(A(i), Dream, Change::Expire);
            self.allies[i].dream_pending = false;
        }
        match self.job.team[i].kit {
            Ward if self.allies[i].meter > 0 => {
                self.resource(i, Event::Decay, 1);
            }
            Chorus => {
                for j in 0..self.allies.len() {
                    if let Some(e) = self.allies[j].fx.find(Song).filter(|e| e.source == i) {
                        self.tick_one(A(j), e);
                    }
                }
            }
            _ => (),
        }
        self.ward_pulse(i);
    }
    pub(crate) fn ward_pulse(&mut self, actor: usize) {
        for (i, u) in self.job.team.iter().enumerate() {
            if u.kit != Ward || self.allies[i].hp <= 0. || self.allies[i].meter == 0 {
                continue;
            }
            let t = &u.params[3];
            let raw = self.max_hp(i) * t[2] + t[4];
            let targets: Vec<_> = self
                .living()
                .filter(|&j| j == actor || self.allies[j].hp <= self.max_hp(j) * t[5])
                .collect();
            for j in targets {
                let healed = self.heal(i, j, raw, None);
                self.gain(i, u.trace[2][0]);
                self.note(Motion::Heal(j), healed);
            }
        }
    }
    pub(crate) fn expanded_support(&mut self, c: Choice) {
        let i = c.actor;
        let u = &self.job.team[i];
        let p = &u.params[c.action as usize];
        let cause = Cause::Action(c.action);
        let live: Vec<_> = self.living().collect();
        match (u.kit, c.action) {
            (Ward, Skill) => {
                for j in live {
                    let d = j.abs_diff(c.target);
                    if d <= 1 {
                        self.heal(i, j, self.max_hp(i) * p[2 * d] + p[2 * d + 1], Some(Skill));
                    }
                }
            }
            (Ward, Ult) => {
                for j in live {
                    if j != i {
                        let v = &self.job.team[j];
                        if !v.special() {
                            self.allies[j].energy =
                                (self.allies[j].energy + v.cap * p[0]).min(v.cap);
                        }
                        self.apply(A(j), WardAtk, v.base_atk * p[1], p[2], i, cause);
                    }
                }
            }
            (Mask, Skill) => {
                let j = c.target;
                let cd = self.crit_damage(i) - self.allies[i].fx.get(Dream);
                self.apply(A(j), Dream, cd * p[0] + p[1], p[2], i, cause);
                self.allies[j].dream_pending = false;
                if i != j && !self.singing(j) {
                    self.pull(j, p[3]);
                }
            }
            (Mask, Ult) => {
                self.sp = (self.sp + p[1] as i32).min(self.sp_cap());
                for j in live {
                    self.apply(A(j), Cipher, p[2], p[3], i, cause);
                }
            }
            (Chorus, Skill) => {
                for j in live {
                    self.apply(A(j), Song, p[0], p[1], i, cause);
                }
                self.gain(i, u.trace[2][0]);
            }
            (Chorus, Ult) => {
                self.allies[i].concerto_atk = self.atk(i) * p[0] + p[2];
                self.allies[i].summon = GAUGE;
                if self.active == Some(i) {
                    self.active = None;
                }
                for j in live {
                    if j != i {
                        self.allies[j].dist = 0.;
                    }
                }
            }
            _ => unreachable!("invalid extension action"),
        }
    }
    pub(crate) fn end_concerto(&mut self, i: usize) {
        self.resource(i, Event::SummonEnd, 1);
        self.allies[i].concerto_atk = 0.;
        self.allies[i].dist = 0.;
    }
    // Per-attack bitset, not the hit journal: speculative branches have no journal.
    pub(crate) fn chorus_attack(&mut self, i: usize) {
        let targets = std::mem::take(&mut self.allies[i].attack_targets);
        if targets == 0 {
            return;
        }
        for (j, v) in self.job.team.iter().enumerate() {
            if v.kit != Chorus || self.allies[j].hp <= 0. {
                continue;
            }
            self.gain(j, v.params[3][1]);
            if self.singing(j) {
                for k in 0..self.enemies.len() {
                    if targets & (1 << k) != 0 {
                        self.strike(j, k, v.params[2][3], 0., Extra);
                    }
                }
            }
        }
    }
    pub(crate) fn incense_action(&mut self, i: usize, act: Action) {
        let u = &self.job.team[i];
        let p = &u.params[act as usize];
        if act == Basic {
            self.gain(i, u.trace[1][0]);
            return;
        }
        let raw = self.atk(i) * p[1] + p[2];
        for j in self.living().collect::<Vec<_>>() {
            self.heal(i, j, raw, Some(act));
        }
        let a = &mut self.allies[i];
        if act == Skill {
            if a.meter == 0 {
                a.summon = GAUGE;
            }
            a.summon = (a.summon - GAUGE * p[3]).max(0.);
        } else if a.meter > 0 {
            a.summon = (a.summon - GAUGE * p[5]).max(0.);
        }
    }
    pub(crate) fn befog(&mut self, i: usize, group: &[usize]) {
        let p = &self.job.team[i].params[2];
        for &k in group {
            self.apply(E(k), Befog, p[3], p[4], i, Cause::Action(Ult));
        }
    }
    pub(crate) fn rescue(&mut self) {
        for (i, u) in self.job.team.iter().enumerate() {
            if u.kit != Incense
                || self.allies[i].hp <= 0.
                || self.allies[i].meter == 0
                || self.allies[i].cooldown > 0.
            {
                continue;
            }
            if self
                .living()
                .any(|j| self.allies[j].hp <= self.max_hp(j) * u.trace[2][0])
            {
                self.allies[i].cooldown = u.trace[2][1];
                self.fuyuan(i, false);
            }
        }
    }
    pub(crate) fn fuyuan(&mut self, i: usize, timed: bool) {
        let t = &self.job.team[i].params[3];
        let before = self.damage;
        let cause = self.cause;
        self.cause = Follow;
        if self.job.model == 4 {
            self.reset_credit();
        }
        self.impacts.clear();
        self.charge = 0;
        self.crossings = 0;
        self.start_follow(i);
        for k in 0..self.enemies.len() {
            if !self.monster(k).proxy {
                self.strike(i, k, t[1], 10., Follow);
            }
        }
        let mut pool: Vec<_> = (0..self.enemies.len())
            .filter(|&k| self.enemies[k].hp > 0. && !self.monster(k).proxy)
            .collect();
        let priority = |k: usize| self.monster(k).weak(Element::Fire) && self.enemies[k].tough > 0.;
        if pool.iter().any(|&k| priority(k)) {
            pool.retain(|&k| priority(k));
        }
        if !pool.is_empty() {
            let k = pool[(self.random() * pool.len() as f64) as usize];
            self.strike(i, k, t[7], 5., Follow);
        }
        let raw = self.atk(i) * t[2] + t[3];
        for j in self.living().collect::<Vec<_>>() {
            let amount = self.heal(i, j, raw, Some(Follow));
            self.note(Motion::Heal(j), amount);
        }
        self.end_follow(i, before, 0);
        if timed {
            self.resource(i, Event::SummonEnd, 1);
            self.allies[i].summon = GAUGE;
        }
        self.reactions();
        self.cause = cause;
    }
}
