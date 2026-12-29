//! A player action owns its targeting and cost. Follow-ups never spend another turn.
use super::*;
impl State<'_> {
    pub(crate) fn execute_rule(&mut self, rule: Rule, c: Choice, spent: f64) {
        let i = c.actor;
        let k = c.target;
        let u = &self.job.team[i];
        let act = c.action;
        let cause = Cause::Action(act);
        let [_, s, z, t] = &u.params;
        let x = &u.enhanced;
        let atk = self.atk(i);
        let hp = self.max_hp(i);
        let h = hp / atk;
        let d = u.armor / atk;
        let r = self.allies[i].runtime.clone();
        let skill = act == Skill;
        let live = self.living().collect::<Vec<_>>();
        let g = self.group();
        if act == Basic {
            self.rule_basic(rule, i, k);
            return;
        }
        match rule {
            IceShield => {
                if skill {
                    self.shield(i, k, u.armor * s[0] + s[3], s[1] + 1., 1.);
                    if self.allies[k].hp >= self.max_hp(k) * s[2] {
                        self.apply(A(k), ShieldTaunt, s[4], s[1] + 1., i, cause);
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.freeze(i, j, z[1] + 0.15, z[3]);
                    }
                }
            }
            Gravity => {
                if skill {
                    for n in 0..3 {
                        let pool = self.group();
                        if pool.is_empty() {
                            break;
                        }
                        let j = if n == 0 {
                            k
                        } else {
                            pool[(self.random() * pool.len() as f64) as usize]
                        };
                        if self.enemies[j].fx.get(Slow) > 0. {
                            self.strike(i, j, t[0], 0., Extra);
                        }
                        self.strike(i, j, s[0], if n == 0 { 10. } else { 5. }, act);
                        if self.chance(i, j, s[1]) {
                            self.apply(E(j), Slow, s[2], s[3], i, cause);
                        }
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.enemies[j].dist += GAUGE * z[1];
                        self.apply(E(j), Slow, z[3], z[2], i, cause);
                        let x = &u.trace[0];
                        if self.chance(i, j, x[0]) {
                            self.apply(E(j), Vulnerable, x[1], x[2], i, Cause::Trace);
                        }
                    }
                    self.gain(i, u.trace[1][0]);
                }
            }
            Detonate => {
                if skill {
                    self.blast(i, k, s[0], s[2], 20., act);
                    self.detonate(i, k, s[1], None);
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        if self.chance(i, j, z[1]) {
                            self.inflict(i, j, Shock, z[3], z[2], 1.);
                        }
                        self.detonate(i, j, z[4], None);
                    }
                }
            }
            Implant => {
                if skill {
                    let options: Vec<_> = live
                        .iter()
                        .map(|&j| self.job.team[j].element)
                        .filter(|&e| !self.monster(k).weak(e))
                        .collect();
                    if !options.is_empty() && self.chance(i, k, s[1]) {
                        let pick = (self.random() * options.len() as f64) as usize;
                        self.implant(i, k, options[pick], s[2] + 1.);
                    }
                    self.apply(E(k), Exposed, s[5], s[6], i, cause);
                } else if self.chance(i, k, z[1]) {
                    self.apply(E(k), Weak, z[2], z[3], i, cause);
                }
                self.strike(
                    i,
                    k,
                    if skill { s[0] } else { z[0] },
                    if skill { 20. } else { 30. },
                    act,
                );
            }
            BloodPrice => {
                if skill {
                    self.drain(i, s[0] * hp);
                    self.strike(i, k, s[1], 20., act);
                } else {
                    self.blast(i, k, z[0], z[1], 30., act);
                }
            }
            Resonance => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.allies[i].runtime.points += s[2] as usize;
                    if self.allies[i].energy + self.allies[i].runtime.points as f64 * t[1] >= u.cap
                    {
                        self.allies[i].runtime.points = 0;
                        self.flat_gain(i, u.cap);
                        self.pull(i, 1.);
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.bounce(i, z[2] as usize, z[1], 5., act);
                    self.allies[i].runtime.phase = 1;
                }
            }
            Circuit => {
                if skill {
                    self.strike(i, k, s[0] * (1. + s[1] * r.phase.min(2) as f64), 20., act);
                    self.allies[i].runtime.phase += 1;
                    if r.phase + 1 < s[4] as usize && self.sp >= 2 {
                        self.pull(i, 1.);
                    } else {
                        self.allies[i].runtime.phase = 0;
                    }
                } else {
                    self.strike(i, k, z[0], 30., act);
                    self.allies[i].runtime.charges = (r.charges + z[1] as usize).min(z[2] as usize);
                }
            }
            Fortress => {
                if skill {
                    self.strike(i, k, s[0], 20., act);
                    self.freeze(i, k, s[1], s[3]);
                } else {
                    self.team_shield(i, u.armor * z[0] + z[2], z[1], 1.);
                }
            }
            Retaliate => {
                if skill {
                    for j in g {
                        let marked = self.enemies[j].fx.get(Marked) > 0.;
                        self.strike(i, j, s[0] + if marked { s[1] } else { 0. }, 10., act);
                        self.remove(E(j), Marked, Change::Remove);
                    }
                } else {
                    self.allies[i].runtime.charges = z[4] as usize;
                    self.apply(A(i), Grit, z[3], z[2], i, cause);
                    self.apply(A(i), ShieldTaunt, z[0], z[2], i, cause);
                }
            }
            WindShear => {
                if skill {
                    for n in 0..=s[0] as usize {
                        let pool = self.group();
                        if pool.is_empty() {
                            break;
                        }
                        let j = if n == 0 {
                            k
                        } else {
                            pool[(self.random() * pool.len() as f64) as usize]
                        };
                        self.strike(i, j, s[1], if n == 0 { 10. } else { 5. }, act);
                        if self.chance(i, j, t[0]) {
                            self.inflict(i, j, Shear, t[1], t[2] + 1., t[3]);
                        }
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.apply(E(j), DotAmp, z[1], z[2], i, cause);
                    }
                    self.gain(i, 10.);
                }
            }
            Fist => {
                if skill {
                    let bleed =
                        (self.monster(k).bars[self.enemies[k].phase] * s[2] / atk).min(s[3]);
                    if self.chance(i, k, s[1]) {
                        self.inflict(i, k, Bleed, bleed, s[4], 1.);
                    }
                } else {
                    self.apply(E(k), Vulnerable, z[2], z[3], i, cause);
                }
                self.strike(
                    i,
                    k,
                    if skill { s[0] } else { z[0] },
                    if skill { 20. } else { 30. },
                    act,
                );
                self.allies[i].runtime.points =
                    (r.points + if skill { 1 } else { z[4] as usize }).min(4);
            }
            Tiles => {
                if skill {
                    self.draw_tiles(i, s[0] as usize);
                    self.apply(
                        A(i),
                        Fervor,
                        (self.allies[i].fx.get(Fervor) + s[1]).min(s[1] * s[2]),
                        1.,
                        i,
                        cause,
                    );
                    self.pull(i, 1.);
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.phase = 1;
                }
            }
            Abyss => {
                if skill {
                    self.heal(i, k, s[0] * atk + s[1], Some(act));
                } else {
                    self.aoe(i, z[0], 20., act);
                }
                self.flower(i);
            }
            Hellscape => {
                if skill {
                    self.drain(i, s[0] * hp);
                    self.allies[i].runtime.phase = s[1] as usize;
                    self.pull(i, 1.);
                } else {
                    let lost = self.allies[i].hp - hp * 0.5;
                    if lost > 0. {
                        self.drain(i, lost);
                    } else {
                        self.heal(i, i, -lost, None);
                    }
                    let bank = self.allies[i].runtime.bank.min(hp * z[6]) / atk;
                    self.blast(
                        i,
                        k,
                        z[0] + h * z[1] + bank * z[5],
                        z[2] + h * z[3] + bank * z[5] * 0.4,
                        30.,
                        act,
                    );
                    self.allies[i].runtime.bank = 0.;
                }
            }
            Bow => {
                if skill {
                    self.allies[i].runtime.charges = s[0] as usize;
                    for j in live {
                        self.apply(
                            A(j),
                            Courage,
                            s[1] * self.job.team[j].base_atk,
                            3.,
                            i,
                            cause,
                        );
                    }
                } else {
                    if r.charges > 0 {
                        self.team_fx(i, Focus, z[1], 2.);
                        self.team_fx(i, Harmony, z[2], 2.);
                    }
                    self.strike(i, k, z[0], 30., act);
                }
            }
            Matrix => {
                if skill {
                    if r.phase > 0 {
                        self.gain(i, 20.);
                    }
                    self.allies[i].runtime.phase = s[2] as usize;
                    self.team_fx(i, Focus, s[4], s[2]);
                } else {
                    self.aoe(i, z[0] * h, 20., act);
                    self.allies[i].runtime.charges = (r.charges + 1).min(2);
                    for j in live {
                        if i != j {
                            self.heal(i, j, hp * 0.05 + 133., Some(act));
                        }
                    }
                }
            }
            Soulsteel => {
                if skill {
                    self.apply(A(i), Focus, t[0], 1., i, cause);
                    self.apply(A(i), Harmony, t[1], 1., i, cause);
                } else {
                    self.apply(
                        A(i),
                        Focus,
                        z[0] + if self.allies[i].fx.get(Focus) > 0. {
                            t[0]
                        } else {
                            0.
                        },
                        1.,
                        i,
                        cause,
                    );
                    self.apply(A(i), Harmony, z[1] + t[1], 1., i, cause);
                }
                self.strike(
                    i,
                    k,
                    if skill { s[0] } else { z[2] },
                    if skill { 20. } else { 30. },
                    act,
                );
            }
            Firekiss => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    for j in g {
                        if j.abs_diff(k) <= 1 && self.chance(i, j, s[2]) {
                            self.inflict(i, j, Burn, s[3], s[4], 1.);
                        }
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.detonate(i, j, z[1], Some(Burn));
                        if self.enemies[j].fx.get(Burn) > 0. {
                            let v = (self.enemies[j].fx.get(Vulnerable) + t[3]).min(t[3] * t[5]);
                            self.apply(E(j), Vulnerable, v, t[4], i, cause);
                        }
                    }
                }
            }
            Invigorate => {
                if skill {
                    let mut n = s[0] * hp + s[1];
                    self.heal(i, k, n, Some(act));
                    for _ in 0..s[3] as usize {
                        let j = live[(self.random() * live.len() as f64) as usize];
                        n *= 1. - s[2];
                        self.heal(i, j, n, Some(act));
                    }
                } else {
                    self.team_heal(i, z[0] * hp + z[1]);
                    self.team_fx(i, Reprieve, t[4] + 1., z[2]);
                }
            }
            Syzygy => {
                if skill && r.phase > 0 {
                    let mut drain = 0.;
                    for j in live {
                        if j != i {
                            drain += self.drain(j, self.max_hp(j) * t[1]);
                        }
                    }
                    self.apply(
                        A(i),
                        Inspire,
                        (drain * t[2]).min(u.base_atk * t[3]),
                        1.,
                        i,
                        cause,
                    );
                    self.blast(i, k, x[0], x[2], 20., act);
                    self.allies[i].runtime.points = r.points.saturating_sub(x[1] as usize);
                    if self.allies[i].runtime.points == 0 {
                        self.allies[i].runtime.phase = 0;
                        self.remove(A(i), Focus, Change::Expire);
                    }
                } else {
                    if skill {
                        self.strike(i, k, s[0], 20., act);
                    } else {
                        self.blast(i, k, z[0], z[2], 30., act);
                    }
                    self.allies[i].runtime.points = (r.points + 1).min(3);
                    if r.phase == 0 && self.allies[i].runtime.points >= t[4] as usize {
                        self.allies[i].runtime.phase = 1;
                        self.apply(A(i), Focus, t[6], 4., i, Cause::Talent);
                        self.pull(i, 1.);
                    }
                }
            }
            Karma => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                } else {
                    let extra = (self.enemies[k].tough.min(40.) / 10. * z[1]).min(z[2]);
                    self.strike(i, k, z[0] * (1. + extra), 40., act);
                }
            }
            Burden => {
                if skill {
                    self.mark(i, k);
                    self.allies[i].runtime.points = 0;
                    self.allies[i].runtime.charges = s[1] as usize;
                    self.apply(E(k), Burdened, t[0], 99., i, cause);
                    self.strike(i, k, s[0], 20., act);
                } else {
                    self.apply(
                        A(k),
                        Inspire,
                        z[0] * self.job.team[k].base_atk,
                        z[1],
                        i,
                        cause,
                    );
                    self.apply(A(k), Momentum, z[2] * self.speed(i), z[1], i, cause);
                }
            }
            Ashen => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.phase = z[3] as usize;
                }
                for j in g {
                    if !skill || j.abs_diff(k) <= 1 {
                        self.ash(i, j);
                    }
                }
            }
            Parry => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.heal(i, i, s[2] * atk + s[3], Some(act));
                } else {
                    self.allies[i].runtime.charges = 1;
                    self.apply(A(i), ShieldTaunt, 99., 1., i, cause);
                    self.apply(A(i), Harmony, z[1], 1., i, cause);
                }
            }
            Prey => {
                if skill {
                    self.mark(i, k);
                    self.allies[i].runtime.points = s[1] as usize;
                    self.apply(E(k), Oath, 0.25, 99., i, cause);
                }
                self.strike(
                    i,
                    k,
                    if skill { s[0] } else { z[0] },
                    if skill { 20. } else { 30. },
                    act,
                );
                if !skill {
                    self.follow(i, |v| {
                        v.strike(i, k, t[2], 10., Follow);
                    });
                }
            }
            Master => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    self.apply(
                        A(k),
                        Momentum,
                        self.job.team[k].base_spd * s[0],
                        99.,
                        i,
                        cause,
                    );
                } else {
                    self.strike(i, k, z[0], 30., act);
                    self.allies[i].runtime.charges = 1;
                }
            }
            Fox => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.phase = s[0] as usize;
                    self.apply(A(k), Mastery, s[1], s[0], i, cause);
                } else {
                    self.aoe(i, z[0], 20., act);
                }
            }
            Besotted => {
                if skill {
                    self.heal(i, k, s[0], Some(act));
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.apply(E(j), BreakAmp, t[0], z[1], i, cause);
                    }
                    self.pull(i, 1.);
                    self.allies[i].runtime.phase = 1;
                }
            }
            Beauty => {
                if skill {
                    self.aoe(i, s[0], 10., act);
                } else if spent >= x[3] {
                    self.aoe(i, x[0], 20., act);
                    self.bounce(i, x[1] as usize, x[2], 5., act);
                } else {
                    self.aoe(i, z[0], 20., act);
                }
            }
            Wager => {
                if skill {
                    self.team_shield(i, s[0] * u.armor + s[1], s[2], s[3]);
                } else {
                    self.allies[i].runtime.points += 1 + (self.random() * z[0]) as usize;
                    self.apply(E(k), Fracture, z[2], z[3], i, cause);
                    self.strike(i, k, z[1] * d, 30., act);
                }
            }
            Deduction => {
                if skill {
                    let tr = &u.trace[0];
                    let limit = tr[2] as usize + if u.rank >= 1 { 4 } else { 0 };
                    self.allies[i].runtime.points =
                        (r.points + self.enemies[k].fx.negatives()).min(limit);
                    self.strike(i, k, s[0], 20., act);
                    let tr = &u.trace[1];
                    if self.chance(i, k, tr[0]) {
                        self.apply(E(k), EffectResDown, tr[1], tr[2], i, Cause::Trace);
                    }
                    let n = self.enemies[k].fx.negatives();
                    if self.random() < t[1] + t[2] * n as f64 {
                        self.follow(i, |v| {
                            v.strike(i, k, t[0], 10., Follow);
                        });
                    }
                } else {
                    self.mark(i, k);
                    self.allies[i].runtime.charges = z[1] as usize;
                    self.strike(i, k, z[0], 30., act);
                }
            }
            Arcana => {
                if skill {
                    self.blast(i, k, s[0], s[0], 20., act);
                } else {
                    self.aoe(i, z[0], 20., act);
                }
                for j in g {
                    if !skill || j.abs_diff(k) <= 1 {
                        self.arcana(i, j);
                        if skill {
                            self.apply(E(j), Weak, s[3], s[4], i, cause);
                        } else {
                            self.apply(E(j), DotAmp, z[2], z[1], i, cause);
                        }
                    }
                }
            }
            Combustion => {
                if !skill {
                    self.allies[i].runtime.phase = 1;
                    self.allies[i].runtime.deadline = Some(self.av + GAUGE / z[3]);
                    self.apply(A(i), Momentum, z[2], 99., i, cause);
                    self.apply(A(i), Flash, z[1], 99., i, cause);
                    self.pull(i, 1.);
                } else if r.phase > 0 {
                    self.implant(i, k, u.element, x[5]);
                    let be = self.break_bonus(i).min(x[8]);
                    self.blast(i, k, x[2] + x[4] * be, x[3] + x[4] * be * 0.5, 30., act);
                    self.heal(i, i, x[6] * hp, Some(act));
                } else {
                    self.drain(i, hp * s[1]);
                    self.flat_gain(i, u.cap * s[2]);
                    self.strike(i, k, s[0], 20., act);
                    self.pull(i, s[3]);
                }
            }
            Porter => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.allies[i].runtime.points += s[2] as usize;
                } else {
                    let n = (r.points + z[0] as usize).min(z[4] as usize);
                    self.strike(i, k, z[1], 10., act);
                    self.bounce(i, n - 1, z[1], 5., act);
                    for j in g {
                        if self.allies[i].attack_targets & (1 << j) != 0 {
                            self.freeze(i, j, z[2], z[3]);
                        }
                    }
                    self.allies[i].runtime.points = 0;
                }
            }
            Debt => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.phase = s[3] as usize;
                    if i != k {
                        self.apply(A(k), DebtSpeed, s[0], s[3], i, cause);
                    }
                } else {
                    self.aoe(i, z[2], 20., act);
                    self.allies[i].runtime.charges = z[1] as usize;
                }
            }
            Duel => {
                if skill {
                    self.mark(i, k);
                    self.allies[i].runtime.phase = s[2] as usize;
                    self.apply(E(k), Vulnerable, s[0], s[2], i, cause);
                    self.pull(i, 1.);
                } else {
                    self.implant(i, k, u.element, z[2]);
                    self.enemies[k].dist += z[1] * GAUGE;
                    self.strike(i, k, z[0], 30., act);
                }
            }
            Sealform => {
                if skill {
                    self.aoe(i, s[0], 10., act);
                } else {
                    self.allies[i].runtime.phase = z[2] as usize;
                    self.apply(A(i), Flash, z[0], z[2], i, cause);
                    self.apply(A(i), Mastery, z[1], z[2], i, cause);
                    self.pull(i, 1.);
                }
            }
            Dance => {
                if skill {
                    self.blast(i, k, s[0], s[0], 20., act);
                    self.allies[i].runtime.phase = s[1] as usize;
                    self.team_fx(i, Flash, s[2], s[1]);
                } else {
                    self.aoe(i, z[0], 20., act);
                    for j in g {
                        self.apply(E(j), Weak, z[2], z[1], i, cause);
                    }
                }
            }
            Interpret => {
                if skill {
                    let boosted = r.charges > 0;
                    let ratio = if boosted {
                        x[0] + r.points as f64 * t[0]
                    } else {
                        s[0]
                    };
                    self.blast(i, k, ratio, ratio, 10., act);
                    self.blast(i, k, ratio, ratio, 5., act);
                    self.aoe(i, if boosted { x[2] } else { s[0] }, 5., act);
                    if boosted {
                        self.allies[i].runtime.charges -= 1;
                        self.allies[i].runtime.points = 1;
                    }
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.charges = 1;
                    self.pull(i, 1.);
                    self.apply(A(i), Inspire, u.base_atk * z[3], z[4], i, cause);
                }
            }
            Oracle => {
                if skill {
                    self.team_fx(i, Synergy, s[0], s[1]);
                    self.allies[i].runtime.flags = 0;
                } else {
                    self.aoe(i, z[0] * h, 20., act);
                    self.allies[i].runtime.phase = z[3] as usize;
                    for j in g {
                        self.apply(E(j), Vulnerable, z[2], z[3], i, cause);
                    }
                }
            }
            Vendetta => {
                if skill {
                    if r.points >= t[2] as usize {
                        self.blast(i, k, x[3] * h, x[4] * h, 30., act);
                        self.allies[i].runtime.points = 0;
                        self.allies[i].runtime.phase = 0;
                    } else if r.phase > 0 {
                        self.drain(i, hp * x[2]);
                        self.blast(i, k, x[0] * h, x[1] * h, 20., act);
                    } else {
                        self.drain(i, hp * s[2]);
                        self.blast(i, k, s[0] * h, s[1] * h, 20., act);
                    }
                } else {
                    self.aoe(i, z[0] * h, 20., act);
                    self.allies[i].runtime.points += z[4] as usize;
                    self.allies[i].runtime.charges = z[3] as usize;
                    self.apply(A(i), Harmony, z[2], z[3], i, cause);
                }
            }
            Sublime => {
                if skill {
                    let n = s[1] as usize;
                    self.implant(i, k, u.element, t[1]);
                    self.strike(i, k, s[0], 10., act);
                    self.bounce(i, n, s[0], 5., act);
                    if self.monster(k).elements.len() + 1 >= t[2] as usize
                        || self.enemies[k].fx.get(Fracture) > 0.
                    {
                        self.bounce(i, n + 1, s[0], 5., Extra);
                    }
                } else {
                    for j in g {
                        self.apply(E(j), Fracture, t[0], 1., i, cause);
                    }
                    self.aoe(i, z[0], 20., act);
                }
            }
            Patron => {
                if skill {
                    self.mark(i, k);
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.apply(E(k), Exposed, s[2], s[3], i, cause);
                } else {
                    self.blast(i, k, z[0], z[3], 30., act);
                    self.deal(k, r.bank * z[2], Some(i));
                    self.allies[i].runtime.bank = 0.;
                }
            }
            Ocean => {
                self.aoe(
                    i,
                    if skill { s[0] } else { z[0] },
                    if skill { 10. } else { 20. },
                    act,
                );
                if !skill {
                    self.allies[i].runtime.phase = z[1] as usize;
                }
                for j in g {
                    self.inflict(i, j, Tide, t[0], s[3], 1.);
                    self.apply(
                        E(j),
                        DotAmp,
                        if skill { s[2] } else { z[2] },
                        s[3],
                        i,
                        cause,
                    );
                }
            }
            Merit => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.points += s[1] as usize;
                    self.apply(A(k), Inspire, atk * s[0], 99., i, cause);
                    self.apply(A(k), Momentum, t[3], 2., i, cause);
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.points += z[1] as usize;
                }
            }
            Bait => {
                self.mark(i, k);
                if skill {
                    self.apply(E(k), Weak, s[3], 2., i, cause);
                    self.strike(i, k, s[0], 20., act);
                    self.allies[i].runtime.points += 1;
                } else {
                    self.strike(i, k, z[0], 30., act);
                    self.allies[i].runtime.points += z[1] as usize;
                }
            }
            Gems => {
                if skill {
                    if r.points >= t[4] as usize || r.flags != 0 {
                        let n = (r.points / x[1] as usize).min(x[5] as usize);
                        self.allies[i].runtime.points -= n * x[1] as usize;
                        self.allies[i].runtime.flags = 0;
                        self.strike(i, k, x[0], 20., act);
                        self.bounce(i, n, x[2], 2., act);
                    } else {
                        self.strike(i, k, s[0], 20., act);
                    }
                } else {
                    self.refund(z[3] as i32);
                    for j in g {
                        self.apply(E(j), Vulnerable, z[4], z[5], i, cause);
                        self.strike(i, j, if j == k { z[0] } else { z[1] }, 20., act);
                    }
                    self.allies[i].runtime.points += z[2] as usize;
                }
            }
            Treasury => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.allies[i].runtime.points = (r.points + 1).min(t[1] as usize);
                    self.apply(A(i), Fervor, s[4], s[5], i, cause);
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.bounce(i, z[2] as usize, z[1], 5., act);
                    self.allies[i].runtime.points = 0;
                }
            }
            Assist => {
                if skill {
                    self.team_fx(i, Synergy, s[0], s[1]);
                    self.allies[i].runtime.charges = s[1] as usize;
                } else {
                    self.aoe(i, z[8], 20., act);
                    self.allies[i].runtime.points += z[7] as usize;
                }
            }
            Shark => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.allies[i].runtime.points = (r.points + s[2] as usize).min(t[1] as usize);
                    self.apply(E(k), Vulnerable, s[4], s[3], i, cause);
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.points = t[1] as usize;
                }
            }
            Syncopation => {
                if skill {
                    for j in live {
                        self.apply(A(j), Inspire, atk * s[0] + s[2], s[1], i, cause);
                    }
                    self.allies[i].runtime.phase = s[1] as usize;
                } else {
                    self.aoe(i, z[0], 20., act);
                    self.team_fx(i, ChorusHit, z[2], z[1]);
                    self.allies[i].runtime.charges = z[1] as usize;
                }
            }
            Bat => {
                if skill {
                    self.blast(i, k, s[0], s[0], 20., act);
                } else {
                    self.strike(i, k, z[0], 30., act);
                }
            }
            Magma => {
                if skill {
                    self.apply(A(i), Grit, s[0], s[2], i, cause);
                    self.apply(A(i), ShieldTaunt, 99., s[2], i, cause);
                    self.allies[i].runtime.points = (r.points + 1).min(t[2] as usize);
                } else {
                    self.aoe(i, z[0] + d * z[1], 20., act);
                    self.allies[i].runtime.charges = 1;
                }
            }
            Backup => {
                if skill {
                    self.strike(i, k, s[0], 10. * s[1], act);
                    self.bounce(i, 4, s[0], 5., act);
                } else {
                    self.team_fx(i, Mastery, z[2], z[0]);
                    self.team_fx(i, SuperBreak, z[1] + 0.2 * (6 - g.len()) as f64 * 0.5, z[0]);
                }
            }
            Account | Beatified | Aureus | Crimson | Weaver | Newbud | Coreflame | Rainbow
            | Midnight | Comrade | Recollection | Wrath | Fever | Mem | Stream | Fortune
            | Learning | Vixen | Highscore | Wish | Toast | Punchline => {
                self.special_action(rule, c)
            }
        }
    }
    fn rule_basic(&mut self, rule: Rule, i: usize, k: usize) {
        let u = &self.job.team[i];
        let [b, s, z, t] = &u.params;
        let x = &u.enhanced;
        let r = self.allies[i].runtime.clone();
        let h = self.hp_scale(i);
        let d = u.armor / self.atk(i);
        match rule {
            Hellscape if r.phase > 0 => {
                self.drain(i, self.max_hp(i) * x[0]);
                self.blast(i, k, x[1] + h * x[3], x[2] + h * x[4], 20., Basic);
                self.allies[i].runtime.phase -= 1;
            }
            Fist if r.points >= 2 => {
                self.allies[i].runtime.points -= 2;
                self.strike(i, k, x[0] * 3. + x[1], 20., Basic);
                self.detonate(i, k, t[1], Some(Bleed));
            }
            Tiles if r.phase > 0 => {
                self.apply(A(i), Inspire, u.base_atk * t[0], 1., i, Cause::Talent);
                self.blast(i, k, x[0], x[1], 20., Basic);
                self.allies[i].runtime.tiles = [0; 3];
                self.allies[i].runtime.phase = 0;
            }
            Resonance if r.phase > 0 => {
                self.aoe(i, x[0], 10., Basic);
                self.strike(i, k, x[3], 10., Basic);
                self.allies[i].runtime.phase = 0;
            }
            Master if r.phase > 0 => {
                let mut n = x[2] as usize;
                if r.charges > 0 {
                    n += z[1] as usize;
                }
                for _ in 0..x[3] as usize {
                    if self.random() < x[1] + if r.charges > 0 { z[2] } else { 0. } {
                        n += 1;
                    } else {
                        break;
                    }
                }
                for _ in 0..n {
                    self.strike(i, k, x[0], 5., Basic);
                }
                self.allies[i].runtime.phase = 0;
                self.allies[i].runtime.charges = 0;
                self.allies[i].runtime.points = r.points.saturating_sub(t[0] as usize);
            }
            Fox if r.phase > 0 => {
                self.blast(i, k, x[0], x[1], 10., Basic);
                self.allies[i].runtime.phase -= 1;
            }
            Besotted if r.phase > 0 => {
                self.strike(i, k, x[0], 20., Basic);
                self.allies[i].runtime.phase = 0;
                self.team_heal(i, t[1]);
            }
            Magma if r.points >= 4 || r.charges > 0 => {
                self.blast(i, k, x[0], x[1], 20., Basic);
                self.allies[i].runtime.points = r.points.saturating_sub(4);
                self.allies[i].runtime.charges = 0;
            }
            Sealform if r.phase > 0 => {
                for _ in 0..2 {
                    self.blast(i, k, x[0], x[1], 10., Basic);
                }
                self.aoe(i, x[4], 10., Basic);
                self.allies[i].runtime.phase -= 1;
            }
            Combustion if r.phase > 0 => {
                self.strike(i, k, x[0], 15., Basic);
                self.heal(i, i, x[1] * self.max_hp(i), Some(Basic));
            }
            Duel if r.phase > 0 => {
                self.strike(i, k, x[0], 20., Basic);
                self.allies[i].runtime.phase -= 1;
                if self.enemies[k].tough == 0. {
                    self.allies[i].runtime.points = (r.points + 1).min(t[4] as usize);
                    self.allies[i].runtime.phase = 0;
                }
            }
            Weaver if r.phase > 0 => self.blast(i, k, x[0] + x[2], x[1] + x[3], 20., Basic),
            Coreflame if r.phase > 0 => {
                self.blast(i, k, x[0], x[1], 20., Basic);
                self.allies[i].runtime.points += x[2] as usize;
            }
            Recollection if r.phase > 0 => self.aoe(i, x[0] * h, 10., Basic),
            Wrath if r.deadline.is_some() => {
                self.strike(i, k, x[0] * h, 10., Basic);
            }
            Stream if r.phase > 0 => {
                self.blast(
                    i,
                    k,
                    x[0] + x[9] * r.phase as f64,
                    x[1] + x[10] * r.phase as f64,
                    10.,
                    Basic,
                );
                let applause = self.award_count(i);
                if applause > 0 {
                    let hits = self.allies[i].attack_targets;
                    for j in self.group() {
                        if hits & (1 << j) != 0 {
                            self.joy(i, j, if j == k { t[2] } else { t[3] }, applause, 0.);
                        }
                    }
                    self.joy_group(i, applause, 0., r.phase, t[0]);
                }
                self.gain(i, s[0]);
                self.allies[i].runtime.phase = 0;
            }
            Highscore if r.phase > 0 => self.silver(i),
            Highscore => {
                self.strike(i, k, b[0], 10., Basic);
                let n = self.award_count(i);
                if n > 0 {
                    self.joy(i, k, t[2], n, 0.);
                }
            }
            Learning if r.charges > 0 => {
                self.aoe(i, x[0] * d, 30., Basic);
                self.pearl(i, u.armor * x[1] + x[3]);
                if let Some(j) = r.partner.filter(|&j| {
                    self.allies[j].hp > 0. && self.job.team[j].path == star_domain::Path::Elation
                }) {
                    let award = self.award_count(i);
                    if award > 0 {
                        for k in self.group() {
                            self.scaled_joy_extra(i, k, x[4], award);
                            self.scaled_joy_extra(j, k, u.params[2][1], award);
                        }
                    }
                }
                self.allies[i].runtime.charges -= 1;
            }
            Learning => {
                self.strike(i, k, b[0] * d, 10., Basic);
            }
            Wish => self.joy(i, k, b[0], self.award_count(i), 10.),
            Shark if r.points >= s[3] as usize => {
                self.blast(i, k, x[0], x[1], 20., Basic);
                self.bounce(i, r.points - s[3] as usize, x[2], 0., Basic);
                self.allies[i].runtime.points = 0;
            }
            Syncopation if r.phase > 0 => self.aoe(i, x[0], 10., Basic),
            Oracle => self.blast(i, k, b[0] * h, b[1] * h, 10., Basic),
            Debt | Fortune => self.blast(i, k, b[0], b[1], 10., Basic),
            Wager => {
                self.strike(i, k, b[0] * d, 10., Basic);
            }
            Matrix | Vendetta | Newbud | Rainbow | Midnight | Recollection | Wrath | Fever => {
                self.strike(i, k, b[0] * h, 10., Basic);
            }
            _ => {
                self.strike(i, k, b[0], 10., Basic);
            }
        }
        match rule {
            Fist if r.points < 2 => self.allies[i].runtime.points += 1,
            Firekiss if self.chance(i, k, 0.8) => self.inflict(i, k, Burn, s[3], s[4], 1.),
            WindShear if self.chance(i, k, t[0]) => {
                self.inflict(i, k, Shear, t[1], t[2] + 1., t[3])
            }
            Ashen => self.ash(i, k),
            Arcana if self.chance(i, k, b[1]) => self.arcana(i, k),
            Vixen if self.award_count(i) > 0 => {
                self.scaled_joy_extra(i, k, t[1], self.award_count(i))
            }
            Bow if r.cooldown == 0 => {
                self.strike(i, k, t[0], 10., Extra);
                self.allies[i].runtime.cooldown = 2;
            }
            Magma if r.charges == 0 && r.points < 4 => self.allies[i].runtime.points += 1,
            Highscore if r.phase == 0 => self.add_jokes(1),
            Fever => self.musician(i),
            Circuit => self.allies[i].runtime.phase = 0,
            // The three-prize cap resets per stream, the pity counter does not.
            Stream => self.allies[i].runtime.points = 0,
            _ => (),
        }
    }
    pub(super) fn draw_tiles(&mut self, i: usize, n: usize) {
        for _ in 0..n {
            let k = (self.random() * 3.) as usize;
            let r = &mut self.allies[i].runtime;
            if r.phase > 0 {
                break;
            }
            r.tiles[k] += 1;
            if r.tiles.iter().sum::<u8>() > 4 {
                let mut best = 0;
                for j in 0..3 {
                    if r.tiles[j] != 0 && (r.tiles[best] == 0 || r.tiles[j] < r.tiles[best]) {
                        best = j;
                    }
                }
                r.tiles[best] -= 1;
            }
            if r.tiles[k] == 4 {
                r.phase = 1;
            }
        }
    }
    pub(super) fn ash(&mut self, i: usize, k: usize) {
        let t = &self.job.team[i].params[3];
        let n = (self.enemies[k].fx.get(Vulnerable) + t[2])
            .max(t[1])
            .min(t[1] + (t[3] - 1.) * t[2]);
        self.apply(E(k), Vulnerable, n, t[4], i, Cause::Talent);
        self.inflict(i, k, Ash, t[5], t[4], 1.);
    }
    pub(super) fn arcana(&mut self, i: usize, k: usize) {
        let t = &self.job.team[i].params[3];
        let base = self.dot(i, k, t[0]);
        let inc = self.dot(i, k, t[2]);
        let n = (self.enemies[k].fx.get(Arcane) + inc)
            .max(base)
            .min(base + inc * (t[7] - 1.));
        self.apply(E(k), Arcane, n, 2., i, Cause::Talent);
    }
}
