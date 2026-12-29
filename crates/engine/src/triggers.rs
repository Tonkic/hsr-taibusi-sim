//! Model-2 actor-owned reactions. Apply in roster order, including automatic effects.
use super::*;
use Fx::*;
use Subject::{Ally as A, Enemy as E};
impl State<'_> {
    fn boxer(&mut self, i: usize) {
        let x = self.job.team[i].suit();
        let a = &mut self.allies[i];
        if (a.combo as f64) < x[1] {
            a.combo += 1;
            a.permanent += x[0];
        }
    }
    pub(crate) fn stack(&mut self, i: usize, amount: f64, cap: f64) {
        let a = &mut self.allies[i];
        if (a.stack as f64) < cap {
            a.stack += 1;
            a.permanent += amount;
        }
    }
    pub(crate) fn react(&mut self, i: usize, killed: bool) {
        let u = &self.job.team[i];
        let p = &u.cp;
        if u.card == 23002 && !self.allies[i].used {
            self.allies[i].used = true;
            self.heal(i, i, self.atk(i) * p[1], None);
            self.apply(A(i), CardDmg, p[2], 1., i, Cause::Card);
        }
        if killed {
            match u.card {
                20007 | 24001 => self.apply(
                    A(i),
                    CardAtk,
                    u.base_atk * p[p.len() - 2],
                    p[p.len() - 1],
                    i,
                    Cause::Card,
                ),
                20014 => self.apply(A(i), CardSpeed, u.base_spd * p[0], p[1], i, Cause::Card),
                21019 | 21020 => self.apply(
                    A(i),
                    if u.card == 21019 { CardCrit } else { CardCd },
                    p[1],
                    p[2],
                    i,
                    Cause::Card,
                ),
                21027 => self.stack(i, p[1], p[2]),
                21033 => {
                    self.heal(i, i, self.atk(i) * p[1], None);
                }
                _ => (),
            }
            match u.kit {
                Kit::Resurge if u.rank >= 4 => self.gain(i, 15.),
                Kit::Wind if u.rank >= 4 && self.cause == Action::Ult => self.allies[i].dist = 0.,
                Kit::Follow if self.cause == Action::Ult => self.gain(i, u.params[2][1]),
                Kit::Shock => self.apply(
                    A(i),
                    TraceAtk,
                    u.base_atk * u.trace[2][0],
                    u.trace[2][1],
                    i,
                    Cause::Trace,
                ),
                _ => (),
            }
            let a = &self.allies[i];
            if !a.bless_kill
                && a.fx.get(Blessing) > 0.
                && self.job.team[a.fx.source(Blessing)].rank >= 2
            {
                self.gain(i, 5.);
                self.allies[i].bless_kill = true;
            }
        } else {
            if u.four == 105 {
                self.boxer(i);
            }
            if u.four == 113 {
                let x = u.suit();
                self.apply(
                    A(i),
                    SetCrit,
                    (x[0] * x[2]).min(self.allies[i].fx.get(SetCrit) + x[0]),
                    x[1],
                    i,
                    Cause::Set,
                );
            }
            if u.card == 20012 && !self.allies[i].used {
                self.gain(i, p[0]);
                self.allies[i].used = true;
            }
            if u.kit == Kit::Doctor {
                if u.rank >= 4 {
                    self.gain(i, 5.);
                }
                let cap = self.max_hp(i);
                if u.rank >= 1 && !self.allies[i].saved && self.allies[i].hp <= cap * 0.3 {
                    self.allies[i].saved = true;
                    self.heal(i, i, cap * 0.15 + 400., None);
                }
            }
            if let Some(e) = self.allies[i].fx.find(Survive) {
                if self.allies[e.source].hp > 0. {
                    self.gain(e.source, self.job.team[e.source].trace[0][0]);
                }
            }
        }
        self.refresh();
    }
    pub(crate) fn aura(&mut self, i: usize, n: usize) {
        for j in 0..self.allies.len() {
            if self.allies[j].hp <= 0. {
                continue;
            }
            if n == 0 {
                self.remove(A(j), Aura, Change::Expire);
            } else {
                self.apply(
                    A(j),
                    Aura,
                    self.job.team[j].base_atk * self.job.team[i].params[3][0] * n as f64,
                    if self.job.model == 1 { 2. } else { 1. },
                    i,
                    Cause::Talent,
                );
            }
        }
    }
    pub(crate) fn turn(&mut self, i: usize) {
        let u = &self.job.team[i];
        if u.kit == Kit::Break {
            for j in 0..self.allies.len() {
                for e in self.allies[j].fx.items.clone() {
                    if matches!(e.key, FieldBuff | Efficiency | Penetrate) {
                        self.tick_one(A(j), e);
                    }
                }
            }
        }
        if u.card == 21032 {
            self.moon(i);
            self.refresh();
        }
        let a = &mut self.allies[i];
        a.used = false;
        a.bless_kill = false;
        a.follow_ready = true;
        a.advance_cd = a.advance_cd.saturating_sub(1);
        self.gain(i, u.turn);
        if u.kit == Kit::Haste {
            if self.allies[i].turns > 0 && !self.allies[i].prior {
                self.resource(i, Event::Decay, 1);
            }
            self.allies[i].prior = false;
            self.aura(i, self.allies[i].meter);
        }
        if u.four == 106 && self.allies[i].hp <= self.max_hp(i) * u.suit()[0] {
            self.heal(i, i, self.max_hp(i) * u.suit()[1], None);
            self.gain(i, u.suit()[2]);
        }
        if u.card == 21021 {
            let candidates: Vec<_> = self
                .living()
                .filter(|&j| {
                    i != j
                        && !self.job.team[j].special()
                        && self.allies[j].energy < self.job.team[j].cap * u.cp[0]
                })
                .collect();
            if !candidates.is_empty() {
                let j = candidates[(self.random() * candidates.len() as f64) as usize];
                self.allies[j].energy = (self.allies[j].energy + u.cp[1]).min(self.job.team[j].cap);
            }
        }
        for j in 0..self.allies.len() {
            if i != j && self.allies[j].hp > 0. && self.allies[j].next {
                self.allies[j].next = false;
                let p = &self.job.team[j].cp;
                self.apply(
                    A(i),
                    NextDmg,
                    p[p.len() - 2],
                    p[p.len() - 1],
                    j,
                    Cause::Card,
                );
            }
        }
        self.refresh();
    }
    pub(crate) fn ice_break(&mut self, i: usize, k: usize, ratio: f64) {
        let m = self.monster(k);
        let fx = &self.enemies[k].fx;
        let armor = 1000. / (1000. + (m.armor * (1. - fx.get(Weak) - fx.get(Ensnare))).max(0.));
        let scale = armor
            * ((if m.weak(Element::Ice) { 1. } else { 0.8 })
                + self.allies[i].fx.get(Penetrate)
                + fx.get(IceWeak));
        let hit = self.deal(
            k,
            3767.5533
                * (0.5 + m.tough / 40.)
                * ratio
                * scale
                * (1. + self.break_bonus(i))
                * self.direct_factor(i, k),
            Some(i),
        );
        if hit > 0. {
            self.note(Motion::IceBreak, hit);
        }
    }
    pub(crate) fn dot(&self, i: usize, k: usize, ratio: f64) -> f64 {
        let u = &self.job.team[i];
        let f = &self.enemies[k].fx;
        let bonus = match u.card {
            21008 | 21022 | 21026 => u.cp[1],
            21001 => u.cp[0] * u.cp[1].min((f.items.len() + 1) as f64),
            _ => 0.,
        };
        let bonus = if u.kit == Kit::Rules(Rule::Arcana) {
            bonus + ((u.hit - 1.).max(0.) * u.trace[2][0]).min(u.trace[2][1])
        } else {
            bonus
        };
        let armor = self.monster(k).armor * (1. - f.get(Weak) - f.get(Ensnare));
        ratio * self.atk(i) * (1000. / (1000. + armor.max(0.))) * (1. + bonus)
    }
    pub(crate) fn on_hit(&mut self, i: usize, k: usize, act: Action, chance: f64) {
        let u = &self.job.team[i];
        let p = &u.trace[0];
        if u.kit == Kit::Follow && self.random() < chance * p[0] {
            self.apply(E(k), Ember, self.dot(i, k, p[2]), p[1], i, Cause::Trace);
        }
        if u.kit == Kit::Haste && act == Action::Basic && self.random() < chance * p[0] {
            self.apply(
                E(k),
                Spark,
                self.dot(i, k, p[2] * u.params[0][0]),
                p[1],
                i,
                Cause::Trace,
            );
        }
        if u.kit == Kit::Shred && u.rank >= 4 && act == Action::Skill && self.random() < chance {
            self.apply(E(k), IceWeak, 0.12, 2., i, Cause::Soul);
        }
        let cp = &u.cp;
        if u.card == 21015
            && self.enemies[k].fx.get(Ensnare) == 0.
            && self.random() < cp[0] * chance
        {
            self.apply(E(k), Ensnare, cp[1], cp[2], i, Cause::Card);
        }
        if u.card == 23006 && self.enemies[k].fx.get(Web) == 0. && self.random() < chance {
            self.apply(E(k), Web, self.dot(i, k, cp[0]), cp[4], i, Cause::Card);
        }
        if self.allies[i].fx.get(Penetrate) > 0. && !self.enemies[k].extended {
            self.apply(
                E(k),
                Plum,
                1.,
                1.,
                self.allies[i].fx.source(Penetrate),
                Cause::Action(Action::Ult),
            );
        }
    }
    pub(crate) fn post_action(&mut self, c: Choice) {
        use Action::*;
        let i = c.actor;
        let u = &self.job.team[i];
        let p = &u.cp;
        let attacked = !support(u.shapes[c.action as usize]);
        let basic = c.action == Basic;
        let ult = c.action == Ult;
        if attacked {
            if matches!(u.card, 20012 | 21004) && !self.allies[i].used {
                self.gain(i, *p.last().unwrap());
                self.allies[i].used = true;
            }
            let a = &mut self.allies[i];
            if u.card == 21005 {
                let bit = 1 << c.action as u8;
                if a.flags & bit == 0 {
                    a.permanent += p[0];
                    a.flags |= bit;
                }
            }
            if u.card == 23006 {
                a.stack = (a.stack + 1).min(p[3] as usize);
                if a.stack > a.combo_card {
                    a.extra_speed += u.base_spd * p[2];
                }
                a.combo_card = a.stack;
            }
            if u.four == 105 {
                self.boxer(i);
            }
            if u.four == 107 {
                self.allies[i].flags &= !8;
            }
            match u.kit {
                Kit::Wind if self.random() < u.trace[1][0] => self.apply(
                    A(i),
                    TraceSpeed,
                    u.base_spd * u.trace[1][1],
                    u.trace[1][2],
                    i,
                    Cause::Trace,
                ),
                Kit::Resurge if basic => self.pull(i, u.trace[2][0]),
                Kit::Sword if !ult && self.enemies.iter().any(|e| e.tough == 0.) => {
                    self.pull(i, u.trace[2][0])
                }
                _ => (),
            }
        }
        if !basic {
            self.resource(i, if ult { Event::Ult } else { Event::Skill }, 1);
        }
        if basic && u.card == 20015 {
            self.pull(i, p[0]);
        }
        if basic && u.card == 21035 {
            self.heal(i, i, self.max_hp(i) * p[1] + p[2], None);
        }
        if !ult && u.card == 21028 {
            for j in self.living().collect::<Vec<_>>() {
                self.heal(i, j, self.max_hp(j) * p[1], None);
            }
        }
        if c.action == Skill {
            if u.card == 20013 {
                self.gain(i, p[0]);
            }
            if u.card == 21007 {
                for (a, v) in self.allies.iter_mut().zip(&self.job.team) {
                    if a.hp > 0. && !v.special() {
                        a.energy = (a.energy + p[1]).min(v.cap);
                    }
                }
            }
            if matches!(u.card, 21025 | 23003) {
                self.allies[i].next = true;
            }
            if u.four == 122 {
                self.allies[i].extra_skill = false;
            }
            match u.kit {
                Kit::Energy => self.apply(
                    A(i),
                    TraceSpeed,
                    u.base_spd * u.trace[0][0],
                    1.,
                    i,
                    Cause::Trace,
                ),
                Kit::Lord => self.apply(
                    A(i),
                    TraceCrit,
                    u.trace[2][0],
                    u.trace[2][1],
                    i,
                    Cause::Trace,
                ),
                Kit::Advance
                    if u.rank >= 1 && self.allies[i].advance_cd == 0 && self.random() < 0.5 =>
                {
                    self.sp = (self.sp + 1).min(self.sp_cap());
                    self.allies[i].advance_cd = 2;
                }
                _ => (),
            }
        }
        if !basic && u.card == 23010 {
            self.allies[i].boosted = true;
        }
        if !basic && u.four == 121 && !attacked && c.target != usize::MAX {
            let x = u.suit();
            self.apply(
                A(c.target),
                SetCd,
                (x[0] * x[2]).min(self.allies[c.target].fx.get(SetCd) + x[0]),
                x[1],
                i,
                Cause::Set,
            );
        }
        if ult {
            if u.card == 21018 {
                for j in self.living().collect::<Vec<_>>() {
                    self.pull(j, p[0]);
                }
            }
            if !attacked {
                if u.card == 23003 {
                    self.allies[i].ults += 1;
                    if self.allies[i].ults % 2 == 1 {
                        self.sp = (self.sp + 1).min(self.sp_cap());
                    }
                }
                if matches!(u.four, 114 | 118) {
                    let x = u.suit();
                    for j in self.living().collect::<Vec<_>>() {
                        let (key, value) = if u.four == 114 {
                            (SetSpeed, x[0] * self.job.team[j].base_spd)
                        } else {
                            (SetBreak, x[0])
                        };
                        self.apply(A(j), key, value, x[1], i, Cause::Set);
                    }
                }
            }
            match u.four {
                104 => self.apply(A(i), SetCd, u.suit()[0], u.suit()[1], i, Cause::Set),
                110 => self.pull(i, u.suit()[0]),
                122 => self.allies[i].extra_skill = true,
                107 => self.allies[i].flags |= 8,
                _ => (),
            }
            match u.kit {
                Kit::Burn => {
                    self.gain(i, u.trace[2][0]);
                    self.pull(i, u.trace[2][1]);
                }
                Kit::Haste if u.rank >= 2 => self.allies[i].prior = true,
                Kit::Ice if u.rank >= 6 => {
                    self.apply(A(i), SoulAtk, u.base_atk * 0.25, 1., i, Cause::Soul)
                }
                _ => (),
            }
            if let Some(e) = self.allies[i].fx.find(Blessing) {
                if self.job.team[e.source].rank >= 1 {
                    self.apply(A(i), SoulSpeed, u.base_spd * 0.2, 1., e.source, Cause::Soul);
                }
            }
        }
        self.refresh();
        if self.job.field == 1 && ult {
            self.apply(
                A(i),
                FieldCd,
                self.job.bonus[0],
                self.job.bonus[1],
                i,
                Cause::Field,
            );
        }
        if self.job.field == 7 && !ult {
            self.jokes += self.job.bonus[1] as usize;
        }
    }
    pub(crate) fn pull(&mut self, i: usize, ratio: f64) {
        self.allies[i].dist = (self.allies[i].dist - GAUGE * ratio).max(0.);
    }
    pub(crate) fn start_follow(&mut self, i: usize) {
        if self.job.model == 4 {
            self.allies[i].follow_parent_negative = std::mem::take(&mut self.negative_event);
        }
        if self.job.model >= 3 {
            self.allies[i].attack_targets = 0;
        }
        for (j, u) in self.job.team.iter().enumerate() {
            let a = &mut self.allies[j];
            if a.hp > 0. {
                if let Some(x) = u.set(315) {
                    a.merit = (a.merit + 1).min(x[0] as usize);
                    if a.merit == x[0] as usize {
                        a.cd = x[2];
                    }
                }
            }
        }
        let u = &self.job.team[i];
        if u.four == 115 {
            self.remove(A(i), SetAtk, Change::Remove);
        }
        if u.four == 120 {
            self.apply(A(i), SetUlt, u.suit()[1], u.suit()[2], i, Cause::Set);
        }
    }
    pub(crate) fn end_follow(&mut self, i: usize, before: f64, segments: usize) {
        if self.job.model >= 3 {
            if self.job.model == 4 {
                self.follow_charge(i);
                self.finish_negative_event(i, self.allies[i].follow_parent_negative);
                let u = &self.job.team[i];
                if u.card == 23008 {
                    let mask = self.allies[i].attack_targets;
                    self.gain(i, u.cp[2] * u.cp[3].min(mask.count_ones() as f64));
                }
            }
            self.chorus_attack(i);
        }
        let u = &self.job.team[i];
        self.allies[i].boosted = false;
        if self.damage > before {
            if segments == 0 && u.kit != Kit::Rules(Rule::Fever) {
                self.gain(i, 5.);
            }
            self.note(Motion::Follow(i, segments), self.damage - before);
            if u.kit == Kit::Follow && u.rank >= 1 {
                self.apply(A(i), SoulSpeed, u.base_spd * 0.2, 2., i, Cause::Soul);
            }
        }
        self.refresh();
    }
    pub(crate) fn extras(
        &mut self,
        i: usize,
        k: usize,
        targets: &[usize],
        act: Action,
        group: &[usize],
    ) {
        let u = &self.job.team[i];
        if u.card == 22000
            && targets
                .iter()
                .any(|&j| self.enemies[j].fx.get(Weak) > 0. || self.enemies[j].fx.get(Ensnare) > 0.)
        {
            self.gain(i, u.cp[1]);
        }
        if u.card == 21029 && act != Action::Ult {
            let j = targets[(self.random() * targets.len() as f64) as usize];
            self.strike(i, j, u.cp[0], 0., Action::Extra);
        }
        if u.kit == Kit::Follow && act == Action::Ult && u.rank >= 6 {
            for _ in 0..2 {
                let live: Vec<_> = group
                    .iter()
                    .copied()
                    .filter(|&j| self.enemies[j].hp > 0.)
                    .collect();
                if !live.is_empty() {
                    let j = live[(self.random() * live.len() as f64) as usize];
                    self.strike(i, j, 0.4 * u.params[2][0], 0., Action::Extra);
                }
            }
        }
        if u.kit == Kit::Doctor && act == Action::Basic && u.rank >= 6 {
            self.strike(i, k, 0.4 * self.max_hp(i) / self.atk(i), 0., Action::Extra);
        }
        if u.kit == Kit::Shred && u.rank >= 6 {
            for &j in targets {
                if self.enemies[j].fx.any() {
                    self.strike(i, j, 0.4, 0., Action::Extra);
                }
            }
        }
        if u.kit == Kit::Energy {
            for j in self.living().collect::<Vec<_>>() {
                if self.allies[j].fx.get(Blessing) > 0. {
                    self.strike(j, k, u.params[3][0], 0., Action::Thunder);
                }
            }
        }
        if let Some(e) = self.allies[i].fx.find(Blessing) {
            self.strike(
                i,
                k,
                self.job.team[e.source].params[1][0],
                0.,
                Action::Thunder,
            );
        }
        for j in self.living().collect::<Vec<_>>() {
            let v = &self.job.team[j];
            let a = &self.allies[j];
            if v.card == 23013 && a.stored > 0. && !a.used {
                let hit = a.stored * v.cp[2];
                let target = targets[(self.random() * targets.len() as f64) as usize];
                self.deal(target, hit, Some(j));
                self.allies[j].used = true;
                self.allies[j].stored = 0.;
            }
            if act == Action::Basic
                && j != i
                && v.kit == Kit::Advance
                && v.rank >= 4
                && self.allies[j].follow_ready
                && self.monster(k).weak(Element::Wind)
                && self.enemies[k].hp > 0.
            {
                self.allies[j].follow_ready = false;
                let parent = std::mem::take(&mut self.impacts);
                let before = self.damage;
                self.start_follow(j);
                self.strike(j, k, 0.8 * v.params[0][0], 10., Action::Follow);
                self.end_follow(j, before, 0);
                self.impacts = parent;
            }
        }
    }
    pub(crate) fn lord(&mut self, i: usize) {
        let u = &self.job.team[i];
        let t = &u.params[3];
        let segments = self.allies[i].meter;
        let before = self.damage;
        self.cause = Action::Follow;
        self.charge = 0;
        self.crossings = 0;
        self.impacts.clear();
        self.start_follow(i);
        let mut vulnerable = [0u8; 5];
        for _ in 0..segments {
            let group: Vec<_> = (0..self.enemies.len())
                .filter(|&k| self.enemies[k].hp > 0. && !self.monster(k).proxy)
                .collect();
            if group.is_empty() {
                break;
            }
            let pos = (self.random() * group.len() as f64) as usize;
            for (j, &k) in group.iter().enumerate() {
                if j.abs_diff(pos) <= 1 {
                    let ratio = t[1]
                        * if j == pos {
                            1.
                        } else {
                            t[4] + if u.rank >= 1 { 0.25 } else { 0. }
                        };
                    self.strike(
                        i,
                        k,
                        ratio * (1. + 0.12 * f64::from(vulnerable[k])),
                        if pos == j { 5. } else { 0. },
                        Action::Follow,
                    );
                }
            }
            if u.rank >= 4 {
                self.gain(i, 2.);
            }
            if u.rank >= 6 {
                let v = &mut vulnerable[group[pos]];
                *v = (*v + 1).min(3);
            }
        }
        self.end_follow(i, before, segments);
        self.resource(i, Event::SummonEnd, 1);
        self.allies[i].summon = GAUGE;
        if u.rank >= 2 {
            self.apply(A(i), SoulDmg, 0.2, 2., i, Cause::Soul);
        }
        self.reactions();
        self.settle();
    }
    pub(crate) fn reactions(&mut self) {
        let old = self.cause;
        self.cause = Action::Follow;
        let v2 = self.job.model >= 2;
        // A bar crosses half HP and breaks at most once before settlement.
        while self.crossings > 0 || self.charge > 0 {
            let crosses = std::mem::take(&mut self.crossings);
            let charge = std::mem::take(&mut self.charge);
            for i in self.living().collect::<Vec<_>>() {
                let u = &self.job.team[i];
                let t = &u.params[3];
                let (count, ratio) = match u.kit {
                    Kit::Ice if crosses > 0 => {
                        if v2 {
                            (crosses, t[1])
                        } else {
                            (1, t[1] * crosses as f64)
                        }
                    }
                    Kit::Follow if v2 && charge > 0 => {
                        if !self.resource(i, Event::Breaks, charge) {
                            continue;
                        }
                        self.resource(i, Event::Release, 1);
                        (1, t[0])
                    }
                    Kit::Follow if !v2 => {
                        self.allies[i].charge = (self.allies[i].charge + charge).min(3);
                        if self.allies[i].charge < 3 {
                            continue;
                        }
                        self.allies[i].charge = 0;
                        (1, t[0])
                    }
                    _ => continue,
                };
                for _ in 0..count {
                    if !(0..self.enemies.len())
                        .any(|k| self.enemies[k].hp > 0. && !self.monster(k).proxy)
                    {
                        break;
                    }
                    if v2 {
                        self.start_follow(i);
                    }
                    let before = self.damage;
                    for k in 0..self.enemies.len() {
                        if !self.monster(k).proxy {
                            self.strike(i, k, ratio, 10., Action::Follow);
                        }
                    }
                    if v2 {
                        self.resource(i, Event::Follow, 1);
                        self.end_follow(i, before, 0);
                    } else if self.damage > before {
                        self.gain(i, 5.);
                        self.note(Motion::Follow(i, 0), self.damage - before);
                    }
                }
            }
            if !v2 {
                break;
            }
        }
        self.cause = old;
    }
}
