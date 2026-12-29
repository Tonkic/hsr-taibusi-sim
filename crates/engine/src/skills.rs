use super::*;
use Action::*;
use Fx::*;
use Subject::{Ally as A, Enemy as E};
fn mitigation(armor: f64) -> f64 {
    1000. / (1000. + armor.max(0.))
}
impl State<'_> {
    pub(crate) fn heal(&mut self, i: usize, j: usize, raw: f64, act: Option<Action>) -> f64 {
        let u = &self.job.team[i];
        let cap = self.recovery_cap(j);
        let mut bonus = u.heal;
        if u.kit == Kit::Rules(Rule::Rainbow) {
            let x = &u.trace[2];
            bonus += ((self.speed(i) - x[0]).max(0.).min(x[4]) / x[2]).floor() * x[3];
            if self.allies[j].hp <= self.max_hp(j) * u.trace[0][1] {
                bonus += u.trace[0][2];
            }
        }
        if u.kit == Kit::Incense {
            bonus += (self.break_bonus(i) * u.trace[0][1]).min(u.trace[0][3]);
        }
        if u.card == 21000 && act == Some(Ult) {
            bonus += u.cp[1];
        }
        if u.card == 20001 && matches!(act, Some(Skill | Ult)) {
            bonus += u.cp[0];
        }
        if u.kit == Kit::Medic && u.rank >= 1 && self.allies[j].hp <= cap * 0.5 {
            bonus += 0.2;
        }
        if u.kit == Kit::Doctor && self.allies[j].hp <= cap * u.params[3][0] {
            bonus += u.params[3][1];
        }
        let target = &self.job.team[j];
        let received =
            if target.kit == Kit::Rules(Rule::Wrath) && self.allies[j].runtime.deadline.is_some() {
                target.trace[1][2]
            } else {
                0.
            };
        let amount = (cap - self.allies[j].hp)
            .max(0.)
            .min(raw * (1. + bonus) * (1. + received));
        self.allies[j].hp += amount;
        self.allies[i].healing += amount;
        if self.job.model == 4 && amount > 0. {
            self.repair_erosion(j, amount);
            self.healing_event(i, j, amount);
            if i != j && u.four == 125 && !self.allies[i].runtime.rain_triggered {
                self.allies[i].runtime.rain_triggered = true;
                let x = u.suit();
                for v in self.living().collect::<Vec<_>>() {
                    self.apply(A(v), Rainfall, x[1], x[2], i, Cause::Set);
                }
            }
        }
        if u.card == 23013 {
            self.allies[i].stored += amount;
        }
        amount
    }
    pub(crate) fn strike(&mut self, i: usize, k: usize, ratio: f64, cut: f64, act: Action) -> bool {
        self.scaled_strike(i, k, ratio, cut, act, false)
    }
    pub(super) fn scaled_strike(
        &mut self,
        i: usize,
        k: usize,
        ratio: f64,
        cut: f64,
        act: Action,
        joy: bool,
    ) -> bool {
        if self.enemies[k].hp <= 0. {
            return false;
        }
        let u = &self.job.team[i];
        let m = self.monster(k);
        let v2 = self.job.model >= 2;
        if self.job.model >= 3 && matches!(act, Basic | Skill | Ult | Follow) {
            let first_target = self.allies[i].attack_targets & (1 << k) == 0;
            if self.job.model == 4 && u.card == 23024 && first_target {
                self.apply(E(k), Mirage, 1., 1., i, Cause::Card);
            }
            self.allies[i].attack_targets |= 1 << k;
        }
        let element = if act == Thunder {
            Element::Thunder
        } else {
            u.element
        };
        let weak = m.weak(element) || (self.job.model == 4 && self.implanted(k, element));
        let (delta, rate, cd, ignore, pen) = self.scaling(i, k, act);
        let extra = if self.job.model == 4 {
            self.modifiers(i, k, act, joy)
        } else {
            Default::default()
        };
        let (delta, cd, ignore, pen) = (
            delta + extra.bonus,
            cd + extra.cd,
            ignore + extra.ignore,
            pen + extra.pen,
        );
        let (delta, cd) = if self.job.model >= 3 {
            let (d, c) = self.expanded_bonus(i, act);
            let (d, c) = if u.kit == Kit::Dragon {
                let a = &self.allies[i];
                let stack = (a.dragon_hit as f64).min(u.params[3][1]);
                (
                    d + stack * u.params[3][0],
                    c + (a.dragon_crit as f64).min(u.params[1][1]) * u.params[1][0]
                        + if weak { u.trace[2][0] } else { 0. },
                )
            } else {
                (d, c)
            };
            (delta + d, cd + c)
        } else {
            (delta, cd)
        };
        let a = &self.allies[i];
        let f = &a.fx;
        let e = &self.enemies[k];
        let phase = e.phase;
        let resist = (if weak { 1. } else { 0.8 }) + f.get(Penetrate) + a.penetration + pen;
        let armor = mitigation(m.armor * (1. - e.fx.get(Weak) - ignore));
        let mut atk = self.atk(i);
        if v2
            && e.tough == 0.
            && self
                .living()
                .any(|j| self.job.team[j].kit == Kit::Break && self.job.team[j].rank >= 2)
        {
            atk += u.base_atk * 0.4;
        }
        if matches!(u.kit, Kit::Medic | Kit::Ward) && act == Basic {
            atk = self.max_hp(i);
        }
        let mut bonus = if act == Thunder { u.thunder } else { u.bonus } + f.get(Boost);
        bonus += f.get(AdvanceBuff) + f.get(FieldBuff) + f.get(Resurge);
        if act == Basic {
            bonus += u.basic_bonus;
        }
        if act == Skill {
            bonus += f.get(SkillUp);
        }
        bonus += delta;
        let mut guard = if e.tough > 0. { 0.9 } else { 1. };
        if self.job.boss {
            guard *= if e.tough > 0. { 0.5 } else { 2. };
            if self.job.boss_field && act == Basic {
                guard *= 1.25;
            }
        }
        if u.kit == Kit::Ice && act == Skill && e.hp >= m.bars[phase] / 2. {
            bonus += u.params[1][2];
        }
        if self.job.model == 4 {
            bonus += self.rule_bonus(i, k, act);
            if self.allies[i].renewed {
                bonus += 0.5;
            }
            guard *= self.direct_factor(i, k);
            if let Some(r) = &self.strife {
                bonus += f64::from(r.glory[i]) * 0.3;
            }
        }
        let base = if joy {
            bonus = 0.;
            ratio
        } else {
            atk * ratio + if v2 { 0. } else { f.get(Blessing) }
        };
        let efficiency = 1. + f.get(Efficiency) + f.get(Flash);
        if self.job.model == 4 {
            guard *= (1.
                + e.fx.get(Vulnerable)
                + e.fx.get(Exposed)
                + extra.vuln
                + self.invasion_vulnerability(k))
                * (1. + extra.final_bonus);
        }
        let fixed = u.kit == Kit::Chorus && act == Extra && self.singing(i);
        let crit = if !self.can_crit_target(i, k) {
            false
        } else if fixed {
            u.params[2][4] >= 1.
        } else {
            self.random() < rate
        };
        let cd = if fixed {
            u.params[2][5]
        } else {
            cd + self.enemies[k].fx.get(Fracture)
        };
        let critical = if crit { 1. + cd } else { 1. };
        let truth = self.allies[i].fx.get(Vigil);
        let dealt = self.deal(
            k,
            base * (1. + bonus) * critical * resist * armor * guard,
            Some(i),
        );
        if self.job.model == 4 && dealt > 0. {
            for (a, unit) in self.allies.iter_mut().zip(&self.job.team) {
                if unit.kit == Kit::Rules(Rule::Fever) && unit.rank >= 1 && a.hp > 0. {
                    a.runtime.bank += dealt;
                }
            }
        }
        if self.job.model == 4 && dealt > 0. && truth > 0. {
            self.deal_true(k, dealt * truth, i);
        }
        if act == Follow && u.four == 115 {
            let x = u.suit();
            let n = u.base_atk * x[0];
            self.apply(
                A(i),
                SetAtk,
                (n * x[1]).min(self.allies[i].fx.get(SetAtk) + n),
                x[2],
                i,
                Cause::Set,
            );
        }
        if let Some(x) = u.set(316) {
            if m.weak(Element::Fire) {
                self.apply(A(i), SetBreak, x[1], 1., i, Cause::Set);
            }
        }
        if self.job.model == 4 && cut > 0. {
            self.super_break(i, k, cut * efficiency, armor * resist, weak);
        }
        if (weak || (self.job.model == 4 && self.omni(i, act)))
            && !self.toughness_locked(k)
            && self.enemies[k].tough > 0.
            && cut > 0.
        {
            self.enemies[k].tough = (self.enemies[k].tough - cut * efficiency).max(0.);
            if self.enemies[k].tough == 0. {
                self.breaks += 1;
                if self.job.model == 4 {
                    self.negative_event = true;
                }
                self.charge += if m.elite { 3 } else { 1 };
                let target = &mut self.enemies[k];
                if target.invasion.rehearsal {
                    target.invasion.rehearsal = false;
                    target.moves = 2;
                }
                target.invasion.charging = false;
                self.enemies[k].dist += GAUGE * 0.25;
                if self.job.boss {
                    self.enemies[k].dist += GAUGE * 1.5;
                }
                for (j, v) in self.job.team.iter().enumerate() {
                    if self.allies[j].hp > 0. && v.kit == Kit::Sword {
                        let speed = v.base_spd
                            * v.params[3][0]
                            * if v.rank >= 6 && self.allies[j].fx.get(SwordSpeed) > 0. {
                                2.
                            } else {
                                1.
                            };
                        self.apply(A(j), SwordSpeed, speed, v.params[3][1], j, Cause::Talent);
                    }
                }
                let (direct, dot) = m.breaks(element, phase);
                let mut scale = armor * resist * (1. + self.break_bonus(i));
                if self.job.model >= 3 {
                    scale *= 1. + self.enemies[k].fx.get(Befog);
                }
                if self.job.field == 3 {
                    scale *= 1. + (self.kills as f64).min(self.job.bonus[1]) * self.job.bonus[0];
                }
                let hit = self.deal(k, direct * scale * self.direct_factor(i, k), Some(i));
                if dot != 0. {
                    self.apply(E(k), Dot, dot * scale, 2., i, Cause::Break);
                }
                if v2 {
                    if u.four == 111 {
                        self.gain(i, u.suit()[1]);
                    }
                    if u.card == 20017 {
                        self.heal(i, i, self.max_hp(i) * u.cp[0], None);
                    }
                    if u.card == 24000 {
                        self.apply(A(i), CardDmg, u.cp[2], u.cp[3], i, Cause::Card);
                    }
                    if u.kit == Kit::Follow && u.rank >= 4 && act == Skill {
                        self.charge += 1;
                    }
                    for (j, v) in self.job.team.iter().enumerate() {
                        if v.kit == Kit::Break && self.allies[j].hp > 0. {
                            if v.rank >= 4 {
                                self.apply(A(j), SoulBreak, 1., 3., j, Cause::Soul);
                            }
                            self.ice_break(j, k, v.params[3][1]);
                        }
                    }
                }
                self.note(Motion::Break(self.enemies[k].serial, i), hit);
                if self.job.boss_field {
                    for a in &mut self.allies {
                        if a.hp > 0. {
                            a.dist = 0.;
                        }
                    }
                }
            }
        }
        crit
    }
    fn support_action(&mut self, c: Choice) {
        let i = c.actor;
        let u = &self.job.team[i];
        let p = &u.params[c.action as usize];
        let skill = c.action == Skill;
        let v2 = self.job.model >= 2;
        if matches!(u.kit, Kit::Chorus | Kit::Ward | Kit::Mask) {
            self.expanded_support(c);
            return;
        }
        let atk = if v2 { self.atk(i) } else { u.atk };
        let cause = Cause::Action(c.action);
        for (j, v) in self.job.team.iter().enumerate() {
            if self.allies[j].hp <= 0. || (c.target != usize::MAX && c.target != j) {
                continue;
            }
            if v.kit == Kit::Wind && self.allies[j].cooldown == 0. {
                self.allies[j].penetration = v.params[3][0];
                self.allies[j].cooldown = v.params[3][1];
            }
            match u.kit {
                Kit::Doctor if skill => {
                    self.heal(i, j, u.hp * p[0] + p[3], Some(Skill));
                    self.apply(A(j), Rain, u.hp * p[1] + p[4], p[2], i, cause);
                }
                Kit::Doctor => {
                    if u.rank >= 2 && self.allies[j].hp <= 0.3 * self.max_hp(j) {
                        self.apply(A(j), SoulRain, u.hp * 0.06 + 160., 1., i, Cause::Soul);
                    }
                    self.heal(i, j, u.hp * p[0] + p[1], Some(Ult));
                }
                Kit::Medic => {
                    let b = if v2 && skill {
                        let amount =
                            self.max_hp(i) * (p[0] + if u.rank >= 6 { 0.06 } else { 0. }) + p[1];
                        let old = self.allies[j].fx.get(Survive);
                        self.apply(A(j), Survive, amount, p[2], i, cause);
                        self.allies[j].hp = self
                            .max_hp(j)
                            .min(self.allies[j].hp + (amount - old).max(0.));
                        if u.rank >= 4 {
                            self.apply(A(j), SoulAtk, self.max_hp(i) * 0.03, 1., i, Cause::Soul);
                        }
                        3
                    } else {
                        usize::from(!skill)
                    };
                    self.heal(i, j, u.hp * p[b] + p[b + 1], Some(c.action));
                    let t = &u.params[3];
                    self.apply(A(j), Rain, u.hp * t[1] + t[2], t[0], i, Cause::Talent);
                }
                Kit::Energy if skill => {
                    self.apply(
                        A(j),
                        Atk,
                        (atk * p[3]).min(v.base_atk * p[1]),
                        p[2],
                        i,
                        cause,
                    );
                    self.apply(A(j), Blessing, v.atk * p[0], p[2], i, cause);
                }
                Kit::Energy => {
                    if !v.special() {
                        self.allies[j].energy = (self.allies[j].energy + p[0]).min(v.cap);
                    }
                    self.apply(A(j), Boost, p[2], p[1], i, cause);
                }
                Kit::Advance if skill => {
                    self.allies[j].dist = 0.;
                    self.apply(
                        A(j),
                        AdvanceBuff,
                        p[0],
                        if v2 { p[2] } else { 1. },
                        i,
                        cause,
                    );
                    if u.rank >= 2 {
                        self.allies[j].pending = true;
                    }
                }
                Kit::Advance => {
                    self.apply(A(j), WindAtk, v.base_atk * p[0], p[3], i, cause);
                    self.apply(A(j), Crit, p[1] * u.cd + p[2], p[3], i, cause);
                }
                Kit::Haste => self.apply(A(j), Speed, p[0], p[1], i, cause),
                Kit::Break if skill => {
                    self.apply(A(j), FieldBuff, p[0], p[2], i, cause);
                    self.apply(A(j), Efficiency, p[1], p[2], i, cause);
                }
                Kit::Break => self.apply(A(j), Penetrate, p[0], p[1], i, cause),
                _ => unreachable!("invalid compiled target"),
            }
        }
    }
    pub(crate) fn attack(&mut self, c: Choice) {
        let i = c.actor;
        let u = &self.job.team[i];
        let v2 = self.job.model >= 2;
        let act = c.action;
        let cause = Cause::Action(act);
        let enhanced = u.kit == Kit::Burn && self.allies[i].meter != 0 && act == Skill;
        let p = if enhanced {
            &u.enhanced
        } else {
            &u.params[act as usize]
        };
        let talent = &u.params[3];
        if u.card == 24000 {
            self.stack(i, u.cp[0], u.cp[1]);
        }
        if v2 && u.kit == Kit::Resurge && act == Skill {
            let mult = if u.rank >= 2 && self.allies[i].fx.get(Haste) > 0. {
                2.
            } else {
                1.
            };
            self.apply(A(i), Haste, p[1] * u.base_spd * mult, p[2], i, cause);
        }
        let shape = if enhanced {
            Shape::Blast
        } else {
            u.shapes[act as usize]
        };
        let mut group: Vec<_> = (0..self.enemies.len())
            .filter(|&k| !self.monster(k).proxy)
            .collect();
        if group.is_empty() {
            group.extend(0..self.enemies.len());
        }
        let pos = group.iter().position(|&k| k == c.target).unwrap_or(0);
        let primary = group[pos];
        if u.kit == Kit::Incense && act == Ult {
            self.befog(i, &group);
        }
        let mut hits = Vec::with_capacity(6);
        match shape {
            _ if u.kit == Kit::Dragon => {
                let x = &u.enhanced;
                let (n, main, side, cut, adjacent) = match (act, c.boost) {
                    (Ult, _) => (3, p[0], p[1], 20., 20.),
                    (_, 1) => (3, x[0], 0., 20., 0.),
                    (_, 2) => (5, x[1], x[2], 30., 10.),
                    (_, 3) => (7, x[3], x[4], 40., 20.),
                    _ => (2, p[0], 0., 10., 0.),
                };
                let spread = if act == Ult { n } else { n - 3.min(n) };
                for h in 0..n {
                    hits.push((primary, main / n as f64, cut / n as f64));
                    if side > 0. && h >= n - spread {
                        for (j, &k) in group.iter().enumerate() {
                            if j.abs_diff(pos) == 1 {
                                hits.push((k, side / spread as f64, adjacent / spread as f64));
                            }
                        }
                    }
                }
            }
            Shape::All if u.kit == Kit::Incense && act == Skill => {
                hits.extend(group.iter().map(|&k| (k, p[0], 10.)))
            }
            Shape::All => hits.extend(group.iter().map(|&k| (k, p[0], 20.))),
            Shape::Blast => {
                for (j, &k) in group.iter().enumerate() {
                    if j == pos {
                        hits.push((k, p[0], 20.));
                    } else if j.abs_diff(pos) == 1 {
                        hits.push((k, p[if enhanced { 4 } else { 1 }], 10.));
                    }
                }
            }
            Shape::Bounce => {
                hits.push((primary, p[0], 10.));
                for _ in 0..4 + usize::from(u.rank >= 1) {
                    let j = (self.random() * group.len() as f64) as usize;
                    hits.push((group[j], p[0], 5.));
                }
            }
            _ => {
                let mut ratio = p[0];
                if act == Ult {
                    match u.kit {
                        Kit::Wind if self.enemies[primary].fx.get(Slow) > 0. => ratio += p[1],
                        Kit::Resurge => self.apply(A(i), Resurge, talent[0], 1., i, cause),
                        _ => (),
                    }
                }
                hits.push((primary, ratio, [10., 20., 30.][act as usize]));
            }
        }
        if u.rank >= 1 {
            match (u.kit, act) {
                (Kit::Ice, Basic)
                    if self.enemies[primary].hp
                        <= self.monster(primary).bars[self.enemies[primary].phase] / 2. =>
                {
                    hits.push((primary, 0.4, 0.))
                }
                (Kit::Shock, Basic) if group.len() > 1 => {
                    let count = usize::from(pos > 0) + usize::from(pos + 1 < group.len());
                    let pick = (self.random() * count as f64) as usize;
                    hits.push((
                        group[if pos > 0 && pick == 0 {
                            pos - 1
                        } else {
                            pos + 1
                        }],
                        p[0] * 0.6,
                        5.,
                    ));
                }
                (Kit::Sword, Skill) if self.enemies[primary].tough == 0. => {
                    self.sp = (self.sp + 1).min(self.sp_cap())
                }
                _ => (),
            }
        }
        let mut unique = vec![];
        for (k, ratio, cut) in hits {
            if u.kit == Kit::Dragon && k == primary {
                let a = &mut self.allies[i];
                a.dragon_hit += 1;
                if c.boost >= 2 && a.dragon_hit >= 4 {
                    a.dragon_crit += 1;
                }
            }
            if !unique.contains(&k) {
                unique.push(k);
            }
            let crit = self.strike(i, k, ratio, cut, act);
            if self.enemies[k].hp <= 0. {
                continue;
            }
            let m = self.monster(k);
            let mut chance = u.hit * (1. - m.resist);
            if v2 {
                if u.card == 20004 && (self.allies[i].turns as f64) < u.cp[1] {
                    chance += u.cp[0] * (1. - m.resist);
                }
                self.on_hit(i, k, act, chance);
            }
            match (u.kit, act) {
                (Kit::Wind, Skill) if crit && self.random() < chance * p[3] => {
                    self.apply(E(k), Slow, p[1], p[2], i, cause)
                }
                (Kit::Shred, Ult) if self.random() < chance * p[3] => {
                    self.apply(E(k), Weak, p[1], p[2], i, cause)
                }
                (Kit::Sword, Skill) => {
                    let n = if v2 && self.allies[i].fx.get(SwordAtk) > 0. {
                        3
                    } else {
                        1
                    };
                    for j in 0..n {
                        if self.enemies[k].hp <= 0. {
                            break;
                        }
                        if self.enemies[k].tough == 0. || self.random() < p[2] {
                            self.strike(
                                i,
                                k,
                                p[1] * if j == 0 { 1. } else { u.params[2][2] },
                                0.,
                                Extra,
                            );
                            if v2 {
                                self.resource(i, Event::SwordProc, 1);
                                if u.rank >= 2 {
                                    self.apply(A(i), Shielded, 0.2, 1., i, Cause::Soul);
                                }
                            }
                        }
                    }
                }
                (Kit::Shock | Kit::Burn, Skill) => {
                    let (key, b) = if u.kit == Kit::Shock {
                        (Shock, 2)
                    } else {
                        (Burn, 1)
                    };
                    if (u.kit != Kit::Burn || k == primary) && self.random() < chance * p[b] {
                        let value = if v2 {
                            self.dot(i, k, p[b + 2])
                        } else {
                            p[b + 2] * u.atk * mitigation(m.armor)
                        };
                        self.apply(
                            E(k),
                            key,
                            value,
                            p[b + 1] + if enhanced && u.rank >= 2 { 1. } else { 0. },
                            i,
                            cause,
                        );
                    }
                }
                (Kit::Shock, Ult) if self.enemies[k].fx.get(Shock) > 0. => {
                    self.extend(E(k), Shock, p[1])
                }
                (Kit::Shock, Ult) if u.rank >= 4 && self.random() < chance => {
                    let sk = &u.params[1];
                    self.apply(E(k), Shock, self.dot(i, k, sk[4]), sk[3], i, Cause::Soul);
                }
                _ => (),
            }
            if u.kit == Kit::Burn && self.enemies[k].fx.get(Burn) > 0. {
                self.strike(i, k, talent[0], 0., Extra);
                self.gain(i, 5.);
                if v2 {
                    self.heal(i, i, self.max_hp(i) * u.trace[0][0], None);
                    if u.rank >= 4 {
                        let at = group.iter().position(|&x| x == k).unwrap();
                        for (j, &other) in group.iter().enumerate() {
                            if j.abs_diff(at) == 1
                                && self.enemies[other].hp > 0.
                                && self.random() < u.hit * (1. - self.monster(other).resist)
                            {
                                let sk = &u.params[1];
                                self.apply(
                                    E(other),
                                    Burn,
                                    self.dot(i, other, sk[3]),
                                    sk[2],
                                    i,
                                    Cause::Soul,
                                );
                            }
                        }
                    }
                }
            }
        }
        if v2 {
            self.extras(i, primary, &unique, act, &group);
        }
        match u.kit {
            Kit::Shock => {
                for k in group {
                    if self.enemies[k].hp > 0.
                        && (self.enemies[k].fx.get(Shock) > 0. || self.enemies[k].fx.get(Web) > 0.)
                    {
                        self.strike(i, k, talent[0], 0., Extra);
                        if u.rank >= 2 {
                            self.gain(i, 4.);
                        }
                    }
                }
            }
            Kit::Shred if group.iter().any(|&k| self.enemies[k].fx.any()) => {
                self.gain(i, talent[0])
            }
            Kit::Haste => {
                let n = unique
                    .iter()
                    .map(|&k| 1 + usize::from(self.monster(k).weak(Element::Fire)))
                    .sum::<usize>();
                if v2 {
                    self.resource(i, Event::Targets, n);
                    self.aura(i, self.allies[i].meter);
                } else {
                    self.aura(i, n.min(5));
                }
            }
            Kit::Advance => self.allies[i].dist *= 1. - talent[0],
            Kit::Sword if act == Ult => {
                self.allies[i].dist = 0.;
                self.apply(
                    A(i),
                    SwordAtk,
                    p[if v2 { 3 } else { 2 }] * u.base_atk,
                    p[1],
                    i,
                    cause,
                );
            }
            Kit::Resurge => {
                if act == Skill && !v2 {
                    self.apply(A(i), Haste, p[1] * u.base_spd, p[2], i, cause);
                }
                if !self.allies[i].extra && group.iter().any(|&k| self.enemies[k].hp <= 0.) {
                    self.allies[i].extra = true;
                    self.allies[i].dist = 0.;
                    self.apply(A(i), Resurge, talent[0], 1., i, Cause::Talent);
                } else if act != Ult {
                    self.allies[i].extra = false;
                }
            }
            _ => (),
        }
        self.allies[i].penetration = 0.;
    }
    pub(crate) fn step(&mut self, c: Choice) {
        self.line.push(c);
        self.changes.clear();
        if self.job.model == 4 {
            self.reset_credit();
        }
        self.resources.clear();
        self.impacts.clear();
        if c.action == Rival {
            self.choose_rival(c.actor);
            self.resume();
            return;
        }
        if c.action == Wait {
            self.note(Motion::Wait, 0.);
            self.resume();
            return;
        }
        self.cause = c.action;
        let normal = c.action != Ult;
        let interaction =
            c.action == Skill && self.job.team[c.actor].kit == Kit::Rules(Rule::Stream);
        let i = c.actor;
        let u = &self.job.team[i];
        let shape = u.shapes[c.action as usize];
        self.negative_event = false;
        self.glory_action(c);
        let old_sp = self.sp;
        let cost = self.cost(i, c.action);
        let energy = self.action_energy(i, c.action);
        let spent = self.ultimate_cost(i);
        if normal {
            if self.extra_turn.is_none() {
                self.active = None;
                if u.kit != Kit::Rules(Rule::Stream) || self.allies[i].runtime.phase == 0 {
                    self.allies[i].fx.begin();
                }
                self.allies[i].dist = GAUGE;
            }
            if c.boost > 0 {
                let paid = self.allies[i].meter.min(c.boost as usize);
                if paid > 0 {
                    self.resource(i, Event::Release, paid);
                }
                let cost = c.boost as usize - paid;
                self.sp -= cost as i32;
                for _ in 0..cost {
                    self.spent_point();
                }
            } else {
                self.sp = (self.sp - cost).min(self.sp_cap());
                if self.job.model >= 3 {
                    for _ in 0..cost {
                        self.spent_point();
                    }
                }
            }
            if c.action == Basic && self.job.stack_field {
                self.stacks = (self.stacks + 1).min(15);
            }
        } else {
            if u.kit != Kit::Rules(Rule::Highscore) {
                self.allies[i].energy = (self.allies[i].energy - spent).max(0.);
            }
            if self.job.model >= 3 {
                self.ward_pulse(i);
            }
        }
        self.crossings = 0;
        self.charge = 0;
        let before = self.damage;
        let healed = self.allies[i].healing;
        let targets = if self.record && u.self_only(c) {
            vec![i]
        } else if self.record && shape == Shape::Team {
            self.living().collect()
        } else {
            vec![]
        };
        if c.action == Skill && u.four == 109 {
            self.apply(A(i), SetAtk, u.base_atk * u.suit()[0], 1., i, Cause::Set);
        }
        // A Thrill replaces the actual deduction but still counts as SP use.
        let fee = if interaction && self.allies[i].runtime.charges > 0 {
            self.spent_point();
            1
        } else {
            (old_sp - self.sp).max(0) as usize
        };
        if self.job.model == 4 {
            self.gear_before(c, fee);
        }
        if let Kit::Rules(rule) = u.kit {
            if rule == Rule::Gems
                && c.action == Skill
                && (old_sp >= 7 || self.allies[i].runtime.points >= u.params[3][4] as usize)
            {
                self.allies[i].runtime.flags = 1;
                self.allies[i].runtime.points += fee * u.params[3][1] as usize;
            }
            self.execute_rule(rule, c, spent);
            self.rule_extras(c);
        } else if support(shape) {
            self.support_action(c);
        } else {
            self.attack(c);
            if self.job.model == 3 {
                self.chorus_attack(i);
            }
            if u.kit == Kit::Incense {
                self.incense_action(i, c.action);
            }
        }
        if u.kit == Kit::Dragon {
            self.allies[i].dragon_hit = 0;
            self.allies[i].dragon_crit = 0;
        }
        let targets_hit = self.allies[i].attack_targets;
        if self.job.model == 4 {
            self.chorus_attack(i);
        }
        let energy = if c.boost > 0 {
            [0., 30., 35., 40.][c.boost as usize]
        } else {
            energy
        };
        self.gain(i, energy);
        if u.kit == Kit::Mask && c.action == Basic {
            self.gain(i, u.trace[0][0]);
        }
        if self.job.model >= 2 {
            self.post_action(c);
        }
        let incoming = if self.job.model == 4 {
            self.gear_after(c, targets_hit);
            self.after_rule(c, targets_hit, fee, self.damage - before);
            self.paid_boxes(fee)
        } else {
            None
        };
        self.note(
            Motion::Player(c, targets),
            self.damage - before + self.allies[i].healing - healed,
        );
        self.reactions();
        if self.job.model == 4 {
            self.drain_rescue();
        }
        if interaction {
            self.active = Some(i);
        } else if normal && self.extra_turn.is_some() {
            self.finish_extra_turn(i);
        } else if normal {
            self.allies[i].turns += 1;
            self.tick(A(i));
            if self.job.model == 4 {
                self.expire_awards(i);
            }
            if self.allies[i].fx.get(Dream) > 0. && self.allies[i].fx.unchanged(Dream) {
                self.allies[i].dream_pending = true;
            }
            self.allies[i].hp = self.allies[i].hp.min(self.max_hp(i));
            if self.allies[i].pending {
                let src = self
                    .job
                    .team
                    .iter()
                    .position(|u| u.kit == Kit::Advance)
                    .unwrap();
                self.allies[i].pending = false;
                self.apply(A(i), SoulSpeed, u.base_spd * 0.3, 1., src, Cause::Soul);
            }
        }
        self.settle();
        if let Some((owner, award, count)) = incoming {
            self.incoming_boxes(owner, award, count);
        }
        if self.job.model == 4 {
            self.next_extra_turn();
        }
        if self.end == End::Playing
            && self.active.is_none()
            && !self.living().any(|j| self.ready(j))
        {
            self.resume();
        }
    }
}
