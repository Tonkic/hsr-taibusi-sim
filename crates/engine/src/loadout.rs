//! Conditional modifiers are applied to runtime values, never to the input panels.
use super::*;
use Fx::*;
use Subject::Ally as A;
impl Unit {
    pub fn set(&self, id: u16) -> Option<&[f64]> {
        self.sets.iter().find(|x| x.0 == id).map(|x| x.1.as_slice())
    }
    pub(crate) fn suit(&self) -> &[f64] {
        self.set(self.four).expect("missing compiled tier")
    }
}
impl State<'_> {
    pub(crate) fn setup(&mut self) {
        for (i, u) in self.job.team.iter().enumerate() {
            if let Some(x) = u.set(308) {
                if self.speed(i) >= x[1] {
                    self.allies[i].dist *= 1. - x[2];
                }
            }
            if u.kit == Kit::Sword && u.rank >= 6 {
                self.apply(
                    A(i),
                    SwordSpeed,
                    u.base_spd * u.params[3][0],
                    u.params[3][1],
                    i,
                    Cause::Soul,
                );
            }
        }
        for (i, u) in self.job.team.iter().enumerate() {
            if u.card == 21032 {
                self.moon(i);
            }
        }
        self.refresh();
    }
    pub(crate) fn moon(&mut self, i: usize) {
        let prev = self.allies[i].moon;
        let pick = (self.random() * if prev < 0 { 3. } else { 2. }) as i8;
        let n = pick + i8::from(prev >= 0 && pick >= prev);
        self.allies[i].moon = n;
        self.note(Motion::Moon(n), 0.);
    }
    pub(crate) fn refresh(&mut self) {
        let n = (0..self.enemies.len())
            .filter(|&k| self.enemies[k].hp > 0. && !self.monster(k).proxy)
            .count();
        let mut song = [0_f64; 3];
        let bonus = search::sum(self.living().filter_map(|i| {
            let u = &self.job.team[i];
            if u.card == 21032 {
                let k = self.allies[i].moon as usize;
                song[k] = song[k].max(u.cp[k]);
            }
            u.set(302).filter(|x| self.speed(i) >= x[1]).map(|x| x[2])
        }));
        for (a, u) in self.allies.iter_mut().zip(&self.job.team) {
            if a.hp <= 0. {
                continue;
            }
            a.team_atk = bonus + song[0];
            a.moon_cd = song[1];
            a.regen = song[2];
            a.rate = if u.card == 21003 && n <= 2 {
                u.cp[1]
            } else {
                0.
            };
            if u.kit == Kit::Ice && u.rank >= 2 {
                a.rate += 0.03 * a.meter as f64;
            }
        }
    }
    pub fn speed(&self, i: usize) -> f64 {
        let a = &self.allies[i];
        let f = &a.fx;
        let aura = if self.job.model == 4 {
            self.living()
                .map(|j| self.allies[j].fx.get(NewVoice))
                .sum::<f64>()
                * self.job.team[i].base_spd
                + f.get(Coffin)
        } else {
            0.
        };
        self.job.team[i].spd
            + aura
            + f.get(Speed)
            + f.get(Haste)
            + f.get(DebtSpeed)
            + f.get(Momentum)
            + f.get(SwordSpeed)
            + a.extra_speed
            + (f.get(CardSpeed) + f.get(SetSpeed) + f.get(TraceSpeed) + f.get(SoulSpeed))
    }
    pub fn atk(&self, i: usize) -> f64 {
        let a = &self.allies[i];
        let u = &self.job.team[i];
        let f = &a.fx;
        u.atk
            + f.get(Inspire)
            + f.get(Courage)
            + f.get(RhythmAtk)
            + if self.job.model == 4 {
                self.passive_atk(i) + f.get(ReturnedAtk) - self.stolen_attack(i)
            } else {
                0.
            }
            + if self.job.model >= 3 {
                self.extra_atk(i)
            } else {
                0.
            }
            + search::mixed_sum([Atk, Aura, SwordAtk, WindAtk].map(|k| (f.get(k), f.get(k) != 0.)))
            + (f.get(CardAtk) + f.get(SetAtk) + f.get(TraceAtk) + f.get(SoulAtk))
            + u.base_atk
                * (a.permanent + a.team_atk + if self.speed(i) >= 120. { u.station } else { 0. })
    }
    pub fn crit(&self, i: usize) -> f64 {
        let rate = self.raw_crit(i);
        if self.job.team[i].kit == Kit::Rules(Rule::Highscore) {
            rate + (self.allies[i].energy * self.job.team[i].params[3][3]).min((1. - rate).max(0.))
        } else {
            rate
        }
    }
    pub(crate) fn raw_crit(&self, i: usize) -> f64 {
        let a = &self.allies[i];
        let u = &self.job.team[i];
        let f = &a.fx;
        let mut rate = u.crit
            + f.get(Pioneer)
            + if (a.turns as f64) < u.crit_turns {
                u.opening
            } else {
                0.
            };
        if self.job.model >= 2 {
            rate += a.rate
                + f.get(TraceCrit)
                + f.get(Focus)
                + f.get(CardCrit)
                + f.get(SetCrit)
                + if u.kit == Kit::Follow && a.hp >= self.max_hp(i) * u.trace[2][0] {
                    u.trace[2][1]
                } else {
                    0.
                }
                + if u.card == 20016 && a.hp < self.max_hp(i) * u.cp[0] {
                    u.cp[1]
                } else {
                    0.
                };
        }
        if self.job.model == 4 {
            rate += self.passive_crit(i);
        }
        rate
    }
    pub fn crit_damage(&self, i: usize) -> f64 {
        let a = &self.allies[i];
        self.job.team[i].cd
            + a.fx.get(Crit)
            + a.fx.get(Harmony)
            + if self.job.model == 4 {
                self.passive_cd(i)
            } else {
                0.
            }
            + if self.job.model >= 3 {
                self.extra_cd(i)
            } else {
                0.
            }
            + (a.cd + a.fx.get(CardCd) + a.fx.get(SetCd) + a.moon_cd)
    }
    pub(crate) fn break_bonus(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let f = &self.allies[i].fx;
        u.be + f.get(SetBreak)
            + if self
                .enemies
                .iter()
                .any(|e| e.hp > 0. && e.invasion.rival == Some(i))
            {
                2.
            } else {
                0.
            }
            + if u.kit == Kit::Rules(Rule::Combustion) {
                let x = &u.trace[2];
                ((self.atk(i) - x[0]).max(0.) / x[1]).floor() * x[2]
            } else {
                0.
            }
            + f.get(Mastery)
            + f.get(SoulBreak)
            + u.set(307)
                .filter(|x| self.speed(i) >= x[1])
                .map_or(0., |x| x[2])
    }
    pub(crate) fn threat(&self, i: usize) -> f64 {
        let a = &self.allies[i];
        let u = &self.job.team[i];
        let mut v = u.taunt;
        if self.job.model == 4 {
            v *= 1. + a.fx.get(ShieldTaunt);
            if u.kit == Kit::Rules(Rule::Wrath) && a.runtime.deadline.is_some() {
                v *= 1. + u.trace[1][0];
            }
        }
        if self.job.model >= 2
            && matches!(u.kit, Kit::Wind | Kit::Resurge | Kit::Sword)
            && a.hp <= self.max_hp(i) * u.trace[0][0]
        {
            v *= 1. - u.trace[0][1];
        }
        if a.fx.get(Survive) > 0. && u.warrior {
            v *= 1. + self.job.team[a.fx.source(Survive)].params[1][5];
        }
        v
    }
    pub(crate) fn incoming(&self, m: &Monster, i: usize) -> f64 {
        let a = &self.allies[i];
        let u = &self.job.team[i];
        let mut armor = u.armor;
        let mut reduction = 1. - a.fx.get(Shielded);
        if self.job.model == 4 {
            reduction *= 1. - a.fx.get(Grit);
            armor -= u.base_def * a.fx.get(FeastDef);
            reduction *= 1. + a.fx.get(SweepVuln);
        }
        if self.job.model >= 2 {
            if u.kit == Kit::Haste {
                armor += u.base_def * a.meter as f64 * u.trace[2][0];
            }
            if u.set(106).is_some() {
                reduction *= 0.92;
            }
            if let Some(x) = u.set(304) {
                if u.hit - 1. >= x[1] {
                    armor += u.base_def * x[2];
                }
            }
            for j in self.living() {
                let v = &self.job.team[j];
                if v.kit == Kit::Advance && (a.turns as f64) < v.trace[1][0] {
                    armor += u.base_def * v.trace[1][1];
                }
            }
        }
        let factor = 200. + 10. * f64::from(m.level);
        m.attack * (factor / (factor + armor.max(0.))) * reduction
    }
    pub(crate) fn scaling(&mut self, i: usize, k: usize, act: Action) -> (f64, f64, f64, f64, f64) {
        use Action::*;
        let u = &self.job.team[i];
        let p = &u.cp;
        let e = &self.enemies[k];
        let m = self.monster(k);
        let fraction = e.hp / m.bars[e.phase];
        let mut rate = self.crit(i);
        let mut cd = self.crit_damage(i);
        let mut pen = 0.;
        let mut ignore = 0.;
        if self.job.model == 1 {
            return (0., rate, cd, ignore, pen);
        }
        if u.card == 21010 {
            let a = &mut self.allies[i];
            a.stack = if a.mark == e.serial {
                (a.stack + 1).min(p[1] as usize)
            } else {
                1
            };
            a.mark = e.serial;
        }
        let a = &self.allies[i];
        let f = &a.fx;
        let count = if self.job.model == 4 {
            e.fx.negatives()
        } else {
            e.fx.items.len()
        };
        if count > 0 && u.kit == Kit::Rules(Rule::Crimson) && u.rank >= 1 {
            rate += 0.18;
        }
        let v = self.speed(i);
        let mut dmg = match act {
            Skill => u.skill,
            Ult => u.ult,
            Follow => u.follow,
            _ => 0.,
        } + f.get(CardDmg)
            + f.get(NextDmg);
        if count > 0 {
            dmg += u.debuff;
        }
        if act == Ult {
            dmg += f.get(SetUlt);
        }
        if act == Follow {
            if u.card == 23010 && a.boosted {
                dmg += p[2];
            }
            if u.card == 21006 {
                dmg += p[0] + if fraction <= p[1] { p[2] } else { 0. };
            }
            if let Some(x) = u.set(315) {
                dmg += a.merit as f64 * x[1];
            }
            if u.kit == Kit::Ice && u.rank >= 4 {
                dmg += 0.1;
            }
            if u.kit == Kit::Lord && a.meter as f64 >= u.trace[0][0] {
                cd += u.trace[0][1];
            }
        } else if matches!(act, Basic | Skill | Ult) {
            dmg += f.get(SoulDmg);
        }
        match u.card {
            20009 if fraction > p[0] => dmg += p[1],
            20011 if e.fx.get(Slow) > 0. => dmg += p[0],
            21001 => dmg += p[0] * p[1].min(count as f64),
            21010 => dmg += a.stack as f64 * p[0],
            21012 if fraction >= a.hp / self.max_hp(i) => dmg += p[1],
            21017 if matches!(act, Basic | Skill) && a.energy >= u.cap => dmg += p[1],
            21022 if e.fx.get(Shock) > 0. => dmg += p[1],
            21026 if e.fx.get(Burn) > 0. => dmg += p[1],
            23001 => {
                let n = ((v - 100.) / p[1]).trunc().clamp(0., p[4]);
                if matches!(act, Basic | Skill) {
                    dmg += p[2] * n;
                }
                if act == Ult {
                    cd += p[3] * n;
                }
            }
            24001 if fraction <= p[1] => rate += p[2],
            _ => (),
        }
        match u.four {
            108 => {
                ignore += u.suit()[0]
                    + if m.weak(Element::Quantum) {
                        u.suit()[1]
                    } else {
                        0.
                    }
            }
            116 => {
                ignore += u.suit()[0]
                    * u.suit()[1].min(
                        e.fx.items
                            .iter()
                            .filter(|x| matches!(x.key, Dot | Shock | Burn | Ember | Spark | Web))
                            .count() as f64,
                    )
            }
            117 if self.job.model == 4 => {
                let x = u.suit();
                let factor = if f.get(Pioneer) > 0. { 2. } else { 1. };
                cd += factor
                    * if count >= x[4] as usize {
                        x[2]
                    } else if count >= x[3] as usize {
                        x[1]
                    } else {
                        0.
                    };
            }
            117 => {
                cd += if count >= 3 {
                    0.12
                } else if count >= 2 {
                    0.08
                } else {
                    0.
                }
            }
            122 if act == Skill && a.extra_skill => dmg += u.suit()[1],
            107 if a.flags & 8 != 0 && u.element == Element::Fire => dmg += u.suit()[1],
            _ => (),
        }
        for (id, ok) in [
            (306, matches!(act, Follow | Ult)),
            (309, matches!(act, Basic | Skill)),
        ] {
            if let Some(x) = u.set(id) {
                if ok && self.crit(i) >= x[1] {
                    dmg += x[2];
                }
            }
        }
        if let Some(x) = u.set(311) {
            dmg += if v >= x[2] {
                x[4]
            } else if v >= x[1] {
                x[3]
            } else {
                0.
            };
        }
        match u.kit {
            Kit::Wind => {
                if u.rank >= 1 && fraction >= 0.5 {
                    rate += 0.12;
                }
                if act == Basic && e.fx.get(Slow) != 0. {
                    dmg += u.trace[2][0];
                }
            }
            Kit::Advance if act == Basic => rate = 1.,
            Kit::Resurge => {
                if f.get(Resurge) > 0. {
                    pen += u.trace[1][0];
                }
                if u.rank >= 1 && fraction <= 0.8 {
                    rate += 0.15;
                }
            }
            Kit::Shock if u.rank >= 6 && (e.fx.get(Shock) > 0. || e.fx.get(Web) > 0.) => dmg += 0.3,
            Kit::Burn => {
                if u.rank >= 1 && act == Skill && a.meter > 0 {
                    dmg += 0.2;
                }
                if u.rank >= 6 && e.fx.get(Burn) > 0. {
                    dmg += 0.2;
                }
            }
            Kit::Follow => {
                if act == Skill && [Burn, Spark, Ember].iter().any(|&x| e.fx.get(x) != 0.) {
                    dmg += u.trace[1][0];
                }
                if u.rank >= 2 && fraction <= 0.5 {
                    dmg += 0.15;
                }
            }
            Kit::Sword if act == Extra => dmg += u.trace[1][0] * a.meter as f64,
            _ => (),
        }
        if u.element == Element::Ice {
            pen += e.fx.get(IceWeak);
        }
        ignore += e.fx.get(Ensnare);
        let element = if act == Thunder {
            Element::Thunder
        } else {
            u.element
        };
        let b = &self.job.bonus;
        match self.job.field {
            1 if act == Skill => cd += f.get(FieldCd),
            2 if matches!(act, Skill | Ult) => dmg += b[0] + if i == 0 { b[1] } else { 0. },
            4 if act == Basic => dmg += b[0],
            5 if matches!(element, Element::Wind | Element::Thunder) => pen += b[0],
            6 if element == Element::Physical => {
                dmg += b[0];
                pen += b[1];
            }
            _ => (),
        }
        if f.get(Penetrate) > 0. && self.job.team[f.source(Penetrate)].rank >= 1 {
            ignore += 0.2;
        }
        (dmg, rate, cd, ignore, pen)
    }
}
