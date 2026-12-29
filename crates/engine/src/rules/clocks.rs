//! Clocks are absolute AV, not actor turns. Clear a fired clock before any
//! additional attacks, even with no eligible target or at a wave transition.
use super::*;
impl State<'_> {
    pub fn paused(&self, i: usize) -> bool {
        let u = &self.job.team[i];
        (u.kit == R(Fever) && self.allies[i].runtime.deadline.is_some())
            || self
                .living()
                .any(|j| self.job.team[j].kit == R(Coreflame) && self.allies[j].runtime.phase > 0)
    }
    pub(super) fn brand(&mut self, i: usize, k: usize) {
        let z = &self.job.team[i].params[2];
        self.apply(E(k), Weak, z[6], z[7], i, Cause::Talent);
        self.apply(E(k), Vulnerable, z[3], z[7], i, Cause::Talent);
    }
    pub(super) fn forge(&mut self, i: usize, act: Action) {
        let s = &self.job.team[i].params[1];
        let h = self.hp_scale(i);
        self.aoe(i, s[0] * h, 10., act);
        self.bounce(i, s[1] as usize, s[2] * h, 5., act);
    }
    pub(super) fn musician(&mut self, i: usize) {
        let u = &self.job.team[i];
        let t = &u.params[3];
        let r = &self.allies[i].runtime;
        if r.charges == 0 {
            return;
        }
        let count = if r.points >= t[6] as usize {
            3
        } else if r.points >= t[5] as usize {
            2
        } else {
            1
        };
        if r.charges < count {
            self.gain(i, (count - r.charges) as f64 * u.enhanced[12]);
            self.allies[i].runtime.charges = count;
        }
        if count == 3 && self.allies[i].runtime.deadline.is_none() {
            self.allies[i].runtime.deadline = Some(self.av + GAUGE / u.enhanced[10]);
            self.allies[i].runtime.clock = Some(self.av + GAUGE / (self.speed(i) * t[1]));
        }
    }
    pub(super) fn advance_pet(&mut self, i: usize, av: f64) {
        if let Some(at) = self.allies[i].runtime.clock {
            self.allies[i].runtime.clock = Some((at - av).max(self.av));
        }
    }
    pub(super) fn special_action(&mut self, rule: Rule, c: Choice) {
        let i = c.actor;
        let k = c.target;
        let act = c.action;
        let skill = act == Skill;
        let u = &self.job.team[i];
        let [_, s, z, t] = &u.params;
        let x = &u.enhanced;
        let h = self.hp_scale(i);
        let hp = self.max_hp(i);
        let r = self.allies[i].runtime.clone();
        let cause = Cause::Action(act);
        match rule {
            Account => {
                if skill {
                    for j in self.group() {
                        self.remove(E(j), Oath, Change::Transfer);
                    }
                    self.mark(i, k);
                    self.apply(E(k), Oath, s[1], 99., i, cause);
                    self.strike(i, k, s[0] * (1. + s[1]), 20., act);
                } else {
                    self.allies[i].runtime.charges = z[3] as usize;
                }
            }
            Beatified => {
                let v = &self.job.team[k];
                if skill {
                    let summoned = v
                        .resource
                        .as_ref()
                        .is_some_and(|r| r.clock.is_some() && v.kit != Kit::Chorus)
                        || self.allies[k].runtime.clock.is_some();
                    if v.path != star_domain::Path::Shaman {
                        self.pull(k, s[0]);
                        if summoned {
                            self.advance_pet(k, f64::INFINITY);
                            self.allies[k].summon = 0.;
                        }
                    }
                    self.apply(
                        A(k),
                        Synergy,
                        s[1] + if summoned { s[3] } else { 0. },
                        s[2],
                        i,
                        cause,
                    );
                    self.apply(A(k), Focus, t[0], t[1], i, Cause::Talent);
                    if r.partner == Some(k) && r.phase > 0 {
                        self.refund(1);
                    }
                } else {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.phase = z[2] as usize;
                    if !v.special() {
                        self.flat_gain(k, (z[0] * v.cap).max(40.));
                    }
                    self.apply(
                        A(k),
                        Harmony,
                        z[1] * self.crit_damage(i) + z[3],
                        z[2],
                        i,
                        cause,
                    );
                }
            }
            Aureus => {
                if skill {
                    self.strike(i, k, s[0], 20., act);
                    self.follow(i, |v| {
                        v.strike(i, k, t[0], 5., Follow);
                    });
                } else {
                    for _ in 0..z[2] as usize {
                        self.strike(i, k, x[0] + x[1], 5., act);
                    }
                    self.strike(i, k, z[0], 10., act);
                }
            }
            Crimson => {
                if skill {
                    self.crimson_gain(i, k, s[2] as usize);
                    self.blast(i, k, s[0], s[1], 20., act);
                } else {
                    for _ in 0..3 {
                        let Some(j) = self.group().into_iter().max_by(|&a, &b| {
                            self.enemies[a]
                                .fx
                                .get(Rime)
                                .total_cmp(&self.enemies[b].fx.get(Rime))
                        }) else {
                            break;
                        };
                        let old = self.enemies[j].fx.get(Rime);
                        let n = old.min(3.);
                        if n > 0. {
                            let tr = &u.trace[2];
                            let boost =
                                (self.allies[i].fx.get(ThunderCore) + tr[0]).min(tr[0] * tr[1]);
                            self.apply(A(i), ThunderCore, boost, tr[2], i, Cause::Trace);
                        }
                        self.strike(i, j, z[0], 5., act);
                        if n > 0. {
                            self.aoe(i, z[1] * (n + 1.), 0., act);
                        }
                        if old > n {
                            self.apply(E(j), Rime, old - n, 99., i, cause);
                        } else {
                            self.remove(E(j), Rime, Change::Remove);
                        }
                        self.move_slash_marks(i);
                    }
                    self.aoe(i, z[2], 10., act);
                    let tr = &u.trace[2];
                    self.bounce(i, tr[3] as usize, tr[4], 0., act);
                    for target in self.group() {
                        self.remove(E(target), Rime, Change::Remove);
                    }
                    self.allies[i].runtime.points = 0;
                    if let Some(j) = self.primary() {
                        self.crimson_gain(i, j, r.points);
                    } else {
                        self.flat_gain(i, r.points as f64);
                    }
                }
            }
            Weaver => {
                if r.clock.is_none() {
                    self.allies[i].runtime.clock = Some(self.av);
                    self.pull(i, 1.);
                }
                if !skill {
                    self.allies[i].runtime.deadline = Some(self.av + GAUGE / z[3]);
                    self.allies[i].runtime.phase = 1;
                    self.pull(i, 1.);
                } else {
                    self.allies[i].runtime.bank = (r.bank + hp * s[0]).min(hp * t[4] + t[5]);
                }
            }
            Newbud => {
                if skill {
                    let boosted = r.clock.is_some();
                    for j in self.living().collect::<Vec<_>>() {
                        self.drain(j, self.allies[j].hp * if boosted { x[0] } else { s[0] });
                    }
                    if boosted {
                        self.aoe(i, (x[1] + x[2]) * h, 10., act);
                    } else {
                        self.blast(i, k, s[1] * h, s[2] * h, 20., act);
                    }
                } else {
                    self.allies[i].runtime.clock = Some(self.av);
                    self.allies[i].runtime.bank = u.cap * z[2];
                    self.allies[i].runtime.phase = 1;
                    self.pull(i, 1.);
                }
            }
            Rainbow => {
                self.gain(i, if r.charges == 0 { 45. } else { 15. });
                self.allies[i].runtime.charges = 1;
                if skill {
                    self.team_heal(i, hp * s[0] + s[1]);
                } else {
                    self.allies[i].runtime.phase = z[4] as usize;
                    self.team_heal(i, hp * z[0] + z[1]);
                }
                if self.allies[i].runtime.phase > 0 {
                    let bank = self.allies[i].runtime.bank;
                    self.follow(i, |v| v.aoe(i, bank * x[0] / v.atk(i), 10., Follow));
                    self.allies[i].runtime.bank *= x[1];
                }
            }
            Midnight => {
                if r.clock.is_none() {
                    self.allies[i].runtime.clock = Some(self.av);
                }
                if skill {
                    self.drain(i, self.allies[i].hp * s[5]);
                    self.allies[i].runtime.points +=
                        s[1] as usize + if r.phase > 0 { s[4] as usize } else { 0 };
                    if self.allies[i].runtime.points >= x[6] as usize {
                        self.allies[i].runtime.clock = Some(self.av);
                    }
                } else {
                    self.aoe(i, h * t[4] * z[0], 30., act);
                    self.allies[i].runtime.phase = z[1] as usize;
                    self.apply(A(i), Fervor, z[2], 2., i, cause);
                }
            }
            Comrade => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i]
                        .runtime
                        .clock
                        .get_or_insert(self.av + GAUGE / t[4]);
                    self.team_shield(i, s[0] * self.atk(i) + s[1], s[2], s[3]);
                } else {
                    self.team_shield(i, z[3] * self.atk(i) + z[4], z[5], z[6]);
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.charges += z[2] as usize;
                }
            }
            Recollection => {
                if skill {
                    self.flat_gain(i, s[2]);
                    self.team_fx(i, Vigil, s[0], s[1]);
                } else {
                    self.allies[i].runtime.phase = 1;
                    self.team_fx(i, Vigil, s[0], 99.);
                    if r.phase == 0 {
                        self.apply(A(i), Focus, z[2], 99., i, cause);
                    } else {
                        self.aoe(i, h * x[3], 20., act);
                    }
                }
            }
            Wrath => {
                if skill {
                    self.drain(i, hp * s[3]);
                    self.forge(i, act);
                } else {
                    for j in self.group() {
                        self.brand(i, j);
                    }
                    if r.deadline.is_none() {
                        self.drain(i, hp * z[0]);
                        self.allies[i].runtime.deadline = Some(self.av + GAUGE / z[4]);
                        self.apply(A(i), Focus, z[1], 99., i, cause);
                        self.apply(A(i), Harmony, z[2], 99., i, cause);
                        self.apply(A(i), Grit, u.trace[1][1], 99., i, cause);
                    } else {
                        self.aoe(i, x[2] * h, 20., act);
                    }
                }
            }
            Fever => {
                if skill {
                    if r.charges == 0 {
                        self.allies[i].runtime.charges = 1;
                        self.gain(i, x[12]);
                    } else {
                        self.allies[i].runtime.points = (r.points + s[1] as usize)
                            .min(t[4] as usize + if u.rank >= 2 { 20 } else { 0 });
                    }
                    self.musician(i);
                } else {
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.phase = z[1] as usize;
                    self.pull(k, z[0]);
                    let v = &self.job.team[k];
                    if !v.special() {
                        self.flat_gain(k, v.cap * z[2]);
                    }
                }
            }
            Coreflame => {
                if skill {
                    self.blast(i, k, s[0], s[1], 20., act);
                    self.flat_gain(i, s[2]);
                } else {
                    let a = &mut self.allies[i].runtime;
                    a.phase = z[3] as usize;
                    a.points = 4;
                    a.clock = Some(self.av);
                    self.active = None;
                }
            }
            Mem => {
                if r.clock.is_none() {
                    self.allies[i].runtime.points = 90;
                    self.allies[i].runtime.clock = Some(self.av + GAUGE / t[0]);
                } else if skill {
                    self.allies[i].runtime.points += (s[1] * 100.) as usize;
                }
                if !skill {
                    self.aoe(i, z[0], 20., act);
                    self.allies[i].runtime.points += (z[1] * 100.) as usize;
                    self.allies[i].runtime.charges = (r.charges + 1).min(2);
                }
                if self.allies[i].runtime.points >= 100 {
                    self.allies[i].runtime.clock = Some(self.av);
                }
            }
            _ => self.elation_action(rule, c),
        }
    }
    pub(crate) fn automatic(&mut self, owner: Option<usize>, timer: bool) {
        self.reset_credit();
        self.crossings = 0;
        self.charge = 0;
        self.impacts.clear();
        self.cause = Follow;
        if let Some(i) = owner {
            if timer {
                self.allies[i].runtime.deadline = None;
                self.timeout_event(i);
            } else {
                self.allies[i].runtime.clock = None;
                self.pet(i);
            }
        } else {
            self.aha_at = None;
            self.show(self.punchlines, None, true);
        }
        self.reactions();
        self.drain_rescue();
        self.settle();
    }
    pub(super) fn timeout_event(&mut self, i: usize) {
        let r = &mut self.allies[i].runtime;
        match self.job.team[i].kit {
            R(Fever) => {
                let x = &self.job.team[i].enhanced;
                r.points = r
                    .points
                    .saturating_sub((x[7] as usize).max((r.points as f64 * x[11]) as usize));
                if r.points > 0 {
                    r.deadline = Some(self.av + GAUGE / x[10]);
                } else {
                    r.charges = 0;
                    r.clock = None;
                    r.hero = false;
                    self.allies[i].hp = self.allies[i].hp.min(self.max_hp(i));
                    self.pull(i, self.job.team[i].trace[2][0]);
                }
            }
            R(Combustion) => {
                r.phase = 0;
                self.remove(A(i), Momentum, Change::Expire);
                self.remove(A(i), Flash, Change::Expire);
            }
            R(Wrath) => {
                r.points = 0;
                self.allies[i].energy = self.allies[i]
                    .energy
                    .max(self.ultimate_cost(i) * self.job.team[i].trace[0][0]);
                for fx in [Focus, Harmony, Grit] {
                    self.remove(A(i), fx, Change::Expire);
                }
            }
            R(Weaver) => {
                r.clock = None;
                r.phase = 0;
                r.points = r.points.min(1);
                self.gain(i, 20.);
            }
            _ => (),
        }
    }
    fn pet(&mut self, i: usize) {
        let u = &self.job.team[i];
        let [_, _, z, t] = &u.params;
        let x = &u.enhanced;
        let r = self.allies[i].runtime.clone();
        let Some(k) = self.marked(i).or_else(|| self.primary()) else {
            return;
        };
        let h = self.hp_scale(i);
        match u.kit {
            R(Account) => {
                self.mark(i, k);
                self.apply(E(k), Oath, u.params[1][1], 99., i, Cause::Talent);
                self.follow(i, |v| {
                    v.strike(
                        i,
                        k,
                        t[1] + if r.charges > 0 { z[0] } else { 0. },
                        if r.charges > 0 { 30. } else { 20. },
                        Follow,
                    );
                });
                if r.charges > 0 {
                    self.allies[i].runtime.charges -= 1;
                    self.gain(i, 5.);
                }
                self.allies[i].runtime.clock = Some(self.av + GAUGE / t[0]);
            }
            R(Comrade) => {
                if let Some(j) = r.partner.filter(|&j| self.allies[j].hp > 0.) {
                    self.team_shield(i, t[0] * self.atk(i) + t[1], t[2], t[3]);
                    if r.charges > 0 {
                        self.allies[i].runtime.charges -= 1;
                        self.follow(i, |v| {
                            v.aoe(i, z[1] + z[7] * v.atk(j) / v.atk(i), 20., Follow)
                        });
                    }
                    self.allies[i].runtime.clock = Some(self.av + GAUGE / t[4]);
                }
            }
            R(Weaver) => {
                self.follow(i, |v| v.blast(i, k, x[4], x[5], 10., Follow));
                self.gain(i, 5.);
                let n = (r.points + 1).min(x[9] as usize);
                self.allies[i].runtime.points = n;
                self.allies[i].runtime.clock =
                    Some(self.av + GAUGE / (u.spd * t[3] + x[7] * n as f64));
            }
            R(Midnight) => {
                if r.points >= x[6] as usize {
                    self.follow(i, |v| {
                        v.blast(
                            i,
                            k,
                            h * t[4] * x[4] * r.points as f64,
                            h * t[4] * x[5] * r.points as f64,
                            10.,
                            Follow,
                        )
                    });
                    self.refund(1);
                    self.allies[i].runtime.points = 0;
                    self.allies[i].runtime.phase = r.phase.saturating_sub(1);
                    self.gain(i, 5.);
                } else {
                    self.follow(i, |v| {
                        v.strike(
                            i,
                            k,
                            h * t[4] * (x[0] + x[1] * (r.points as f64 / x[2]).floor()),
                            10.,
                            Follow,
                        );
                    });
                    self.gain(i, 15.);
                    self.allies[i].runtime.clock = Some(self.av + GAUGE / t[3]);
                }
            }
            R(Newbud) => {
                self.follow(i, |v| v.aoe(i, x[3] * h, 10., Follow));
                let left = (r.bank - u.cap * 0.25).max(0.);
                self.allies[i].runtime.bank = left;
                if left > 0. {
                    self.allies[i].runtime.clock = Some(self.av + GAUGE / z[0]);
                } else {
                    self.allies[i].runtime.phase = 0;
                    self.follow(i, |v| v.bounce(i, x[5] as usize, h * x[4], 5., Follow));
                }
            }
            R(Mem) => {
                if r.points >= 100 {
                    self.allies[i].runtime.points = 0;
                    let best = self
                        .living()
                        .filter(|&j| j != i)
                        .max_by(|&a, &b| self.atk(a).total_cmp(&self.atk(b)))
                        .unwrap_or(i);
                    self.apply(A(best), Vigil, x[3], x[4], i, Cause::Talent);
                    if best != i {
                        self.pull(best, 1.);
                    }
                } else {
                    self.follow(i, |v| {
                        v.bounce(i, x[1] as usize, x[0], 5., Follow);
                        v.aoe(i, x[2], 10., Follow);
                    });
                    self.allies[i].runtime.points += 5;
                }
                self.allies[i].runtime.clock = Some(self.av + GAUGE / t[0]);
                self.gain(i, if r.points >= 100 { 10. } else { 5. });
            }
            R(Fever) => {
                let stored = r.bank;
                self.allies[i].runtime.bank *= 0.5;
                self.follow(i, |v| {
                    v.aoe(
                        i,
                        h * t[0] * x[1] * if u.rank >= 6 { 2. } else { 1. },
                        10.,
                        Follow,
                    );
                    if u.rank >= 1 {
                        if let Some(target) = v.primary() {
                            v.deal_true(target, stored * (0.11 + r.points as f64 * 0.001), i);
                        }
                    }
                });
                self.allies[i].runtime.clock = Some(self.av + GAUGE / (self.speed(i) * t[1]));
            }
            R(Coreflame) => {
                let n = r.phase.saturating_sub(1);
                self.allies[i].runtime.phase = n;
                if n == 0 {
                    self.follow(i, |v| {
                        v.aoe(i, z[0] / v.group().len().max(1) as f64, 20., Follow)
                    });
                    self.flat_gain(i, 3.);
                    self.pull(i, 1.);
                } else {
                    if r.points >= 4 {
                        self.allies[i].runtime.points -= 4;
                        self.follow(i, |v| {
                            v.bounce(i, 4, x[3], 5., Follow);
                            v.aoe(i, x[4], 10., Follow);
                        });
                    } else {
                        self.follow(i, |v| v.blast(i, k, x[0], x[1], 20., Follow));
                        self.allies[i].runtime.points += x[2] as usize;
                    }
                    self.allies[i].runtime.clock =
                        Some(self.av + GAUGE / (u.base_spd * z[2] * (z[3] - 1.)));
                }
            }
            _ => (),
        }
    }
}
