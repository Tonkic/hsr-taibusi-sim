use super::*;
impl State<'_> {
    // Voluntary costs stop at one HP and bypass barriers. Only actual HP loss counts.
    pub(crate) fn drain_rescue(&mut self) {
        if self.allies.iter().any(|a| a.runtime.pending_rescue) {
            for a in &mut self.allies {
                a.runtime.pending_rescue = false;
            }
            if !self.group().is_empty() {
                self.rescue();
            }
        }
    }
    pub(super) fn drain(&mut self, i: usize, requested: f64) -> f64 {
        let taken = requested.max(0.).min((self.allies[i].hp - 1.).max(0.));
        self.allies[i].hp -= taken;
        if taken > 0.
            && self.enemies.iter().enumerate().any(|(k, e)| {
                e.hp > 0.
                    && matches!(
                        self.monster(k).script,
                        EnemyScript::Griffin | EnemyScript::Archer
                    )
            })
        {
            self.erode(i, taken);
        }
        self.loss_event(i, taken);
        if taken > 0. {
            self.allies[i].runtime.pending_rescue = true;
        }
        taken
    }
    fn loss_event(&mut self, i: usize, taken: f64) {
        if taken <= 0. {
            return;
        }
        let hp = self.max_hp(i);
        let r = &mut self.allies[i].runtime;
        match self.job.team[i].kit {
            R(Hellscape) => {
                r.points += 1;
                r.bank += taken;
            }
            R(Vendetta) => {
                r.points = (r.points + (taken * 100. / hp).round() as usize).min(150);
                if r.points >= 50 && r.phase == 0 {
                    r.phase = 1;
                    self.pull(i, 1.);
                }
            }
            R(Wrath) => {
                r.bank += taken;
            }
            _ => (),
        }
        for j in self.living().collect::<Vec<_>>() {
            if self.job.team[j].kit == R(Newbud) {
                self.sprout(j, taken);
            }
        }
    }
    pub(super) fn sprout(&mut self, i: usize, amount: f64) {
        let r = &mut self.allies[i].runtime;
        if r.phase > 0 {
            r.bank = (r.bank + amount).min(self.job.team[i].cap);
        } else {
            self.flat_gain(i, amount);
        }
    }
    fn absorb(&mut self, i: usize, raw: f64) -> f64 {
        let mut hit = raw.max(0.);
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            if u.kit == R(Learning) {
                let used = self.allies[j].runtime.bank.min(hit * u.params[3][1]);
                self.allies[j].runtime.bank -= used;
                hit -= used;
            }
        }
        if let Some(e) = self.trigger(A(i), Barrier) {
            let left = e.value - hit;
            hit = (hit - e.value).max(0.);
            if left > 0. {
                self.apply(A(i), Barrier, left, e.turns as f64, e.source, e.cause);
            } else {
                self.remove(A(i), Barrier, Change::Remove);
                self.remove(A(i), ShieldTaunt, Change::Remove);
            }
        }
        self.unshielded_loss(i, hit)
    }
    pub(crate) fn unshielded_loss(&mut self, i: usize, mut hit: f64) -> f64 {
        let u = &self.job.team[i];
        let t = &u.params[3];
        let hp = self.max_hp(i);
        let a = &mut self.allies[i];
        let rescue = hit >= a.hp && u.kit == R(Wrath) && a.runtime.deadline.is_some();
        if hit >= a.hp && u.kit == R(Vendetta) && a.runtime.charges > 0 {
            hit = (a.hp - 1.).max(0.);
            a.runtime.charges -= 1;
        }
        hit = hit.min(a.hp);
        a.hp -= hit;
        self.loss_event(i, hit);
        if rescue {
            self.allies[i].runtime.deadline = None;
            self.timeout_event(i);
            self.allies[i].hp = hp * 0.5;
            self.allies[i].runtime.revived = true;
        }
        if self.allies[i].hp <= 0. {
            if u.kit == R(Fortress) && !self.allies[i].runtime.revived {
                self.allies[i].runtime.revived = true;
                self.heal(i, i, t[0] * hp, None);
            } else {
                let healer = self.living().find(|&j| {
                    self.job.team[j].kit == R(Invigorate) && !self.allies[j].runtime.revived
                });
                if let Some(j) = healer {
                    let p = &self.job.team[j].params[3];
                    self.allies[j].runtime.revived = true;
                    self.heal(j, i, p[2] * self.max_hp(j) + p[3], None);
                }
            }
        }
        if self.allies[i].hp > 0. {
            if u.kit == R(Matrix)
                && self.allies[i].hp <= hp * t[1]
                && self.allies[i].runtime.charges > 0
            {
                self.allies[i].runtime.charges -= 1;
                self.heal(i, i, (hp - self.allies[i].hp) * t[2], None);
            }
            if let Some(e) = self.trigger(A(i), Reprieve) {
                let j = e.source;
                if self.allies[j].hp > 0. {
                    let p = &self.job.team[j].params[3];
                    self.heal(j, i, p[0] * self.max_hp(j) + p[1], None);
                    if e.value <= 1. {
                        self.remove(A(i), Reprieve, Change::Expire);
                    } else {
                        self.apply(A(i), Reprieve, e.value - 1., e.turns as f64, j, e.cause);
                    }
                }
            }
        }
        hit
    }
    pub(crate) fn receive(&mut self, i: usize, mut raw: f64) -> f64 {
        for j in self.living().collect::<Vec<_>>() {
            let v = &self.job.team[j];
            let r = &self.allies[j].runtime;
            if v.kit == R(Matrix) {
                raw *= 1. - v.params[3][0];
            }
            if i == j {
                continue;
            }
            let split = match v.kit {
                R(Matrix) if r.phase > 0 => v.params[1][0],
                _ => 0.,
            };
            if split > 0. {
                self.absorb(j, raw * split);
                raw *= 1. - split;
            }
        }
        self.absorb(i, raw)
    }
    pub(super) fn flower(&mut self, i: usize) {
        let t = &self.job.team[i].params[3];
        let r = &mut self.allies[i].runtime;
        if r.phase == 0 {
            r.points += 1;
            if r.points >= t[0] as usize {
                r.points = 0;
                r.phase = t[2] as usize;
            }
        }
    }
    pub(super) fn charged_follow(&mut self, i: usize) {
        let u = &self.job.team[i];
        let t = &u.params[3];
        let r = &self.allies[i].runtime;
        match u.kit {
            R(Hellscape) if r.points >= 5 => {
                self.allies[i].runtime.points -= 5;
                self.follow(i, |v| v.aoe(i, t[3] + t[1] * v.hp_scale(i), 10., Follow));
                self.heal(i, i, t[2] * self.max_hp(i), None);
            }
            R(Wager) if r.points >= t[1] as usize => {
                self.allies[i].runtime.points -= t[1] as usize;
                self.follow(i, |v| {
                    v.bounce(i, t[1] as usize, t[2] * u.armor / v.atk(i), 5., Follow)
                });
                self.team_shield(i, u.armor * 0.072 + 96., 3., 2.);
            }
            R(Karma) if r.points >= t[0] as usize => {
                self.allies[i].runtime.points -= t[0] as usize;
                self.follow(i, |v| v.bounce(i, 3, t[1], 5., Follow));
            }
            R(Wrath)
                if r.points >= (t[0] as usize).saturating_sub(if u.rank >= 2 { 2 } else { 0 })
                    && r.deadline.is_some()
                    && self.allies[i].hp > 1. =>
            {
                self.allies[i].runtime.points -=
                    (t[0] as usize).saturating_sub(if u.rank >= 2 { 2 } else { 0 });
                // Talent plus a full skill; end_follow already gives five.
                self.gain(i, t[1] + self.action_energy(i, Skill) - 5.);
                self.drain(i, self.max_hp(i) * u.params[1][3]);
                self.follow(i, |v| {
                    v.forge(i, Follow);
                    if u.card == 23059 {
                        v.furnace_mark(i, v.allies[i].attack_targets);
                    }
                });
                if u.rank >= 1 {
                    if let Some(at) = &mut self.allies[i].runtime.deadline {
                        *at += GAUGE * 0.15 / u.params[2][4];
                    }
                }
            }
            _ => (),
        }
    }
    pub(crate) fn counter(&mut self, k: usize, target: usize, guarded: bool, hit: f64) {
        self.counter_group(k, &[(target, guarded, hit)]);
    }
    pub(crate) fn counter_group(&mut self, k: usize, hits: &[(usize, bool, f64)]) {
        let Some(&(target, _, _)) = hits.iter().min_by(|a, b| {
            let fraction = |j: usize| self.allies[j].hp / self.max_hp(j);
            fraction(a.0).total_cmp(&fraction(b.0))
        }) else {
            return;
        };
        let guarded = hits.iter().filter(|h| h.1).count();
        for i in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[i];
            let [_, s, z, t] = &u.params;
            let r = self.allies[i].runtime.clone();
            let own = hits.iter().find(|h| h.0 == i);
            match u.kit {
                R(IceShield) if guarded > 0 && r.charges > 0 => {
                    self.allies[i].runtime.charges -= 1;
                    self.follow(i, |v| {
                        v.strike(i, k, t[0], 10., Follow);
                    });
                }
                R(Wager) if guarded > 0 => {
                    self.allies[i].runtime.points +=
                        guarded + usize::from(own.is_some_and(|h| h.1));
                }
                R(Retaliate) if own.is_some() || r.charges > 0 => {
                    self.apply(E(k), Marked, 1., 99., i, Cause::Talent);
                    if r.charges > 0 {
                        self.allies[i].runtime.charges -= 1;
                        self.follow(i, |v| {
                            v.blast(i, k, t[1] + z[1], (t[1] + z[1]) * 0.5, 10., Follow)
                        });
                    } else {
                        self.follow(i, |v| {
                            v.strike(i, k, t[1], 10., Follow);
                        });
                    }
                }
                R(Parry) if own.is_some() || r.charges > 0 => {
                    if own.is_some() {
                        self.gain(i, t[2]);
                    }
                    if r.charges > 0 {
                        self.allies[i].runtime.charges = 0;
                        self.follow(i, |v| {
                            v.blast(i, k, z[0], z[5], 20., Follow);
                            v.bounce(i, z[3] as usize, z[6], 5., Follow);
                        });
                    } else {
                        self.follow(i, |v| v.blast(i, k, t[0], t[1], 10., Follow));
                    }
                }
                R(Abyss)
                    if r.cooldown == 0
                        && self.allies[target].hp > 0.
                        && self.allies[target].hp <= self.max_hp(target) * s[2] =>
                {
                    self.heal(i, target, self.atk(i) * s[0] + s[1], Some(Skill));
                    self.allies[i].runtime.cooldown = s[3] as usize;
                    self.flower(i);
                }
                R(Coreflame) if own.is_some() && r.phase == 0 => self.flat_gain(i, 1.),
                R(Magma) if own.is_some() => {
                    self.allies[i].runtime.points = (r.points + 1).min(t[2] as usize)
                }
                R(Soulsteel) if own.is_some_and(|h| h.2 > 0.) => {
                    self.remove(A(i), Focus, Change::Remove);
                    self.remove(A(i), Harmony, Change::Remove);
                }
                R(Ashen) if r.phase > 0 => self.ash(i, k),
                R(Rainbow) if r.charges > 0 => {
                    let x = &u.enhanced;
                    for &(j, _, _) in hits {
                        if self.allies[j].hp > 0. {
                            self.heal(i, j, x[3] * self.max_hp(i) + x[4], None);
                        }
                    }
                }
                R(Wrath) if own.is_some() && r.deadline.is_some() => {
                    self.allies[i].runtime.points += 1;
                    self.brand(i, k);
                    self.dream_credit(1 << k);
                }
                _ => (),
            }
            self.charged_follow(i);
        }
        self.reactions();
    }
}
