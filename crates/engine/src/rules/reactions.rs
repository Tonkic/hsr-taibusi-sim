//! Trigger accounting is independent of the optional replay journal. Only the
//! outer action dispatches reactive attacks; nested attacks still earn charge.
use super::*;
impl State<'_> {
    pub(crate) fn rule_setup(&mut self) {
        for i in 0..self.allies.len() {
            let u = &self.job.team[i];
            let [_, s, _, t] = &u.params;
            if u.special() {
                self.allies[i].energy = 0.;
            }
            match u.kit {
                R(Beatified) => self.flat_gain(i, u.trace[1][0]),
                R(Debt | Comrade) => self.pull(i, u.trace[1][0]),
                R(Weaver) => {
                    self.allies[i].energy = self.allies[i].energy.max(u.cap * u.trace[2][0])
                }
                R(Deduction) if u.rank >= 1 => self.allies[i].runtime.points = 4,
                R(IceShield) => self.allies[i].runtime.charges = t[1] as usize,
                R(Aureus) => {
                    self.flat_gain(i, 3.);
                    self.allies[i].runtime.charges = 1;
                }
                R(Crimson) => {
                    self.flat_gain(i, u.trace[0][0]);
                    if let Some(k) = self.primary() {
                        self.apply(E(k), Rime, u.trace[0][0], 99., i, Cause::Trace);
                    }
                }
                R(Coreflame) => {
                    self.flat_gain(i, 1.);
                    self.apply(A(i), Inspire, u.base_atk * 0.5, 99., i, Cause::Trace);
                }
                R(Newbud) => self.flat_gain(i, u.cap * 0.3),
                R(Recollection) => {
                    let n = self
                        .living()
                        .filter(|&j| {
                            j != i
                                && (self.job.team[j].path == star_domain::Path::Memory
                                    || matches!(
                                        self.job.team[j].kit,
                                        R(Oracle
                                            | Vendetta
                                            | Sublime
                                            | Patron
                                            | Coreflame
                                            | Ocean
                                            | Merit
                                            | Comrade)
                                    ))
                        })
                        .count();
                    self.flat_gain(i, [0., 2., 3., 6.][n]);
                }
                R(Midnight) => {
                    self.gain(i, 70.);
                    self.allies[i].runtime.clock = Some(self.av);
                }
                R(Wager) => self.team_shield(i, s[0] * u.armor + s[1], s[2], s[3]),
                R(Matrix | Detonate) => self.allies[i].runtime.charges = 1,
                R(Account) => {
                    self.allies[i].runtime.clock = Some(self.av + GAUGE / t[0]);
                    if let Some(k) = self.primary() {
                        self.mark(i, k);
                        self.apply(E(k), Oath, s[1], 99., i, Cause::Talent);
                    }
                }
                R(Arcana) => {
                    for k in self.group() {
                        self.arcana(i, k);
                    }
                }
                R(Tiles) => self.draw_tiles(i, 2),
                R(Fist) => self.allies[i].runtime.points = 1,
                R(Resonance) => self.allies[i].runtime.points = t[0] as usize,
                R(Master) => self.pull(i, 0.25),
                R(Wish) => {
                    self.pull(i, u.trace[2][4]);
                    if u.rank >= 1 {
                        self.flat_gain(i, 5.);
                    }
                }
                R(Wrath) => {
                    let cost = self.ultimate_cost(i);
                    self.allies[i].energy =
                        (cost * 0.5 + u.start).max(cost * u.trace[0][0]).min(u.cap);
                }
                R(Gems) => self.allies[i].runtime.points = t[0] as usize,
                R(Shark) => self.allies[i].runtime.points = s[3] as usize,
                R(Interpret) => self.allies[i].runtime.points = t[5] as usize,
                R(Retaliate) => self.apply(A(i), Grit, t[2], 99., i, Cause::Talent),
                R(Patron) => {
                    self.allies[i].runtime.charges = 1;
                    if let Some(k) = self.primary() {
                        self.mark(i, k);
                    }
                }
                _ => (),
            }
        }
        self.gear_open();
        let cast = self.cast();
        for &i in &cast {
            self.credit_award(i, 20., false);
        }
        self.add_jokes(cast.len());
    }
    pub(crate) fn rule_turn(&mut self, i: usize) {
        self.allies[i].runtime.aging_batches = self.allies[i].runtime.awards.len();
        self.gear_turn(i);
        for a in &mut self.allies {
            a.runtime.rain_triggered = false;
        }
        if let Some(j) = self
            .owner(Wish)
            .filter(|&j| self.allies[j].runtime.partner == Some(i))
        {
            self.flat_gain(j, self.job.team[j].params[1][5]);
        }
        if self.job.team[i].kit == R(Crimson) && self.job.team[i].rank >= 2 {
            if let Some(k) = self.primary() {
                self.crimson_gain(i, k, 1);
            }
        }
        if let Some(j) = self.owner(Learning) {
            let x = &self.job.team[j].trace[1];
            let r = &mut self.allies[j].runtime;
            if i == j {
                r.pearl_credit = 0;
            }
            let gain = (x[0] as usize).min((x[1] as usize).saturating_sub(r.pearl_credit));
            r.pearl_credit += gain;
            self.award(j, gain);
        }
        let u = &self.job.team[i];
        let r = &mut self.allies[i].runtime;
        if u.kit != R(Stream) {
            r.cooldown = r.cooldown.saturating_sub(1);
        }
        match u.kit {
            R(IceShield) => r.charges = u.params[3][1] as usize,
            R(Detonate | Patron | Aureus) => r.charges = 1,
            R(
                Abyss | Matrix | Ashen | Beatified | Debt | Oracle | Dance | Rainbow | Ocean
                | Fortune | Syncopation | Wish,
            ) => r.phase = r.phase.saturating_sub(1),
            R(Wager) => r.flags = 0,
            R(Recollection) => r.flags = 0,
            R(Prey) if self.marked(i).is_none() => self.allies[i].runtime.points = 0,
            _ => (),
        }
        for j in self.living().collect::<Vec<_>>() {
            if self.job.team[j].kit == R(Tiles) {
                self.draw_tiles(j, 1);
            }
        }
    }
    pub(crate) fn reset_credit(&mut self) {
        for a in &mut self.allies {
            a.runtime.healing_credit = [0.; 4];
            a.runtime.pulse = false;
        }
    }
    pub(crate) fn healing_event(&mut self, source: usize, target: usize, amount: f64) {
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            let r = &mut self.allies[j].runtime;
            match u.kit {
                R(Rainbow) if source == j && r.charges > 0 => r.bank += amount,
                R(Newbud) => {
                    let n = amount.min((4080. - r.healing_credit[target]).max(0.));
                    r.healing_credit[target] += n;
                    self.sprout(j, n);
                }
                _ => (),
            }
        }
        self.support_credit(source, target);
    }
    pub(super) fn support_credit(&mut self, source: usize, target: usize) {
        if source == target {
            return;
        }
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            let r = &mut self.allies[j].runtime;
            match u.kit {
                R(Wish) if target == j && !r.wish_credit => {
                    r.wish_credit = true;
                    self.flat_gain(j, u.trace[1][0]);
                }
                R(Fever) if source != j => {
                    if target == j {
                        r.rhythm = u.trace[1][0] as usize;
                    }
                    if !r.pulse {
                        self.lively(j, source, 1);
                    }
                }
                _ => (),
            }
        }
    }
    fn lively(&mut self, j: usize, i: usize, mut gain: usize) {
        let u = &self.job.team[j];
        let x = &u.trace[0];
        let r = &mut self.allies[j].runtime;
        let charge = !r.pulse && r.rhythm > 0;
        if charge {
            r.rhythm -= 1;
        }
        if !r.pulse && u.rank >= 2 {
            gain += 2;
        }
        r.pulse = true;
        r.points =
            (r.points + gain).min(u.params[3][4] as usize + if u.rank >= 2 { 20 } else { 0 });
        let n = r.points as f64;
        if charge {
            self.gain(j, u.trace[1][1]);
        }
        if self.job.team[i].atk > u.atk {
            self.apply(
                A(i),
                RhythmAtk,
                self.max_hp(j) * (x[0] + x[1] * n),
                x[4],
                j,
                Cause::Trace,
            );
        } else {
            self.apply(A(i), RhythmCd, x[2] + x[3] * n, x[4], j, Cause::Trace);
        }
        self.musician(j);
    }
    pub(crate) fn energy_event(&mut self, i: usize, old: f64) {
        let delta = self.allies[i].energy - old;
        if delta <= 0. {
            return;
        }
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            let r = &mut self.allies[j].runtime;
            match u.kit {
                R(Mem) if r.clock.is_some() => {
                    r.bank += delta;
                    let n = (r.bank / u.params[3][2]).floor();
                    r.bank -= n * u.params[3][2];
                    r.points = (r.points + n as usize).min(100);
                    if r.points == 100 {
                        r.clock = Some(self.av);
                    }
                }
                R(Vixen) if i == j => {
                    r.bank += delta.min(u.params[3][2]);
                    if !r.converting {
                        self.credit_award(i, delta, false);
                    }
                }
                _ => (),
            }
        }
    }
    fn attack_credit(&mut self, i: usize, mask: u8, follow: bool) {
        if mask == 0 {
            return;
        }
        self.armor_attack(i, mask);
        self.erosion_attack(i, mask);
        let hits = mask.count_ones() as usize;
        if let Some(j) = self
            .owner(Learning)
            .filter(|_| self.allies[i].runtime.aesthetics)
        {
            self.allies[i].runtime.aesthetics = false;
            let v = &self.job.team[j];
            let n = self.award_count(i);
            let ratio = v.enhanced[4 + self.cast().len()] * if v.rank >= 4 { 2. } else { 1. };
            for k in self.group() {
                if mask & (1 << k) != 0 {
                    self.scaled_joy_extra(i, k, ratio, n);
                }
            }
        }
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            let [_, s, z, t] = &u.params;
            let r = self.allies[j].runtime.clone();
            if u.kit == R(Shark) && !follow && i != j {
                self.allies[j].runtime.points = (r.points + 1).min(t[1] as usize);
            }
            let marked = self.marked(j).filter(|&k| mask & (1 << k) != 0);
            match u.kit {
                R(Wrath) if r.deadline.is_some() => {
                    for k in 0..self.enemies.len() {
                        if mask & (1 << k) != 0 && self.enemies[k].hp > 0. {
                            self.brand(j, k);
                        }
                    }
                    self.allies[j].runtime.points += 1;
                }
                R(Aureus) => {
                    let n = r.points + 1;
                    self.allies[j].runtime.points = n % t[1] as usize;
                    if n >= t[1] as usize {
                        self.flat_gain(j, 1.);
                    }
                }
                R(Wager)
                    if follow && j != i && r.flags < 3 && self.allies[i].fx.get(Barrier) > 0. =>
                {
                    self.allies[j].runtime.flags += 1;
                    self.allies[j].runtime.points += 1;
                }
                R(Account) if j != i && marked.is_some() && (follow || r.charges > 0) => {
                    self.advance_pet(j, GAUGE / t[0] * t[2])
                }
                R(Burden) if r.charges > 0 => {
                    if let Some(k) = marked {
                        self.allies[j].runtime.points += 1;
                        if r.points % 2 == 1 {
                            self.refund(1);
                            self.allies[j].runtime.charges -= 1;
                            if r.charges == 1 {
                                self.remove(E(k), Burdened, Change::Expire);
                            }
                        }
                    }
                }
                R(Interpret) => {
                    self.gain(j, 3. * hits as f64);
                    self.allies[j].runtime.points = (r.points
                        + 1
                        + usize::from(self.job.team[i].path == star_domain::Path::Mage))
                    .min(t[2] as usize);
                }
                R(Master) if r.partner == Some(i) => {
                    self.allies[j].runtime.points = (r.points + 1).min(t[2] as usize);
                    if r.phase == 0 && r.points + 1 >= t[0] as usize {
                        self.allies[j].runtime.phase = 1;
                        self.pull(j, 1.);
                    }
                }
                R(Abyss) if r.phase > 0 => {
                    self.heal(j, i, self.atk(j) * t[1] + t[3], None);
                }
                R(Besotted)
                    if (0..self.enemies.len()).any(|k| {
                        mask & (1 << k) != 0
                            && self.enemies[k]
                                .fx
                                .find(BreakAmp)
                                .is_some_and(|e| e.source == j)
                    }) =>
                {
                    self.heal(j, i, t[1], None);
                }
                R(Fox) if r.phase > 0 && r.partner == Some(i) => {
                    for k in 0..self.enemies.len() {
                        if mask & (1 << k) != 0 {
                            self.apply(E(k), Weak, s[3], s[4], j, Cause::Talent);
                        }
                    }
                }
                R(Debt) if !follow && (j == i || r.phase > 0 && r.partner == Some(i)) => {
                    let mut n = hits;
                    if j == i && r.partner == Some(i) && r.phase > 0 {
                        n *= 2;
                    }
                    if j != i {
                        self.drain(i, self.max_hp(i) * s[1]);
                    }
                    self.allies[j].runtime.points += n;
                }
                R(Oracle) if r.phase > 0 => {
                    if let Some(k) = self.primary() {
                        self.strike(j, k, z[1] * self.hp_scale(j), 0., Extra);
                    }
                }
                R(Fever) if j != i => self.lively(
                    j,
                    i,
                    1 + 2 * usize::from(r.partner == Some(i) && r.phase > 0),
                ),
                R(Merit) if r.partner == Some(i) => {
                    self.allies[j].runtime.points = (r.points + 1).min(s[2] as usize)
                }
                R(Bait) if j != i && marked.is_some() => {
                    self.allies[j].runtime.points = (r.points + 1).min(t[5] as usize)
                }
                _ => (),
            }
        }
    }
    // An inserted attack can earn its own dream, but its debuffs/breaks
    // must not also be consumed by the enclosing action.
    pub(crate) fn finish_negative_event(&mut self, i: usize, parent: bool) {
        if std::mem::replace(&mut self.negative_event, parent) {
            self.dream_credit(self.allies[i].attack_targets);
        }
    }
    pub(crate) fn follow_charge(&mut self, i: usize) {
        let hits = self.allies[i].attack_targets;
        self.fortune_bonus(i, hits, false);
        self.toast_event(i, hits != 0, self.allies[i].runtime.performing);
        self.attack_credit(i, self.allies[i].attack_targets, true);
    }
    fn assist_attack(&mut self, c: Choice, mask: u8, j: usize) {
        let i = c.actor;
        let u = &self.job.team[j];
        let [_, s, z, t] = &u.params;
        let r = self.allies[j].runtime.clone();
        let Some(k) =
            (0..self.enemies.len()).find(|&k| mask & (1 << k) != 0 && self.enemies[k].hp > 0.)
        else {
            return;
        };
        let marked = self.marked(j).filter(|&n| mask & (1 << n) != 0);
        match u.kit {
            R(Detonate) if j != i && c.action == Basic && r.charges > 0 => {
                self.allies[j].runtime.charges = 0;
                self.follow(j, |v| {
                    v.strike(j, k, t[0], 10., Follow);
                    if v.chance(j, k, t[1]) {
                        v.inflict(j, k, Shock, z[3], t[2], 1.);
                    }
                });
            }
            R(Circuit | Aureus) if j != i && r.charges > 0 => {
                self.allies[j].runtime.charges -= 1;
                self.follow(j, |v| {
                    v.strike(j, k, t[0], 10., Follow);
                });
                if u.kit == R(Circuit) {
                    self.refund(1);
                }
            }
            R(Prey) if j != i && r.points > 0 => {
                if let Some(n) = marked {
                    self.allies[j].runtime.points -= 1;
                    self.strike(j, n, t[0], 0., Extra);
                    if (r.points - 1).is_multiple_of(t[1] as usize) {
                        self.follow(j, |v| {
                            v.strike(j, n, t[2], 10., Follow);
                        });
                    }
                }
            }
            R(Deduction | Patron) if j != i && r.charges > 0 => {
                if let Some(n) = marked {
                    self.allies[j].runtime.charges -= 1;
                    self.follow(j, |v| {
                        v.strike(j, n, t[0], 10., Follow);
                    });
                }
            }
            R(Debt) if r.points >= t[2] as usize => {
                self.allies[j].runtime.points -= t[2] as usize;
                self.follow(j, |v| {
                    v.aoe(j, t[4] + if r.charges > 0 { z[0] } else { 0. }, 10., Follow)
                });
                self.allies[j].runtime.charges = r.charges.saturating_sub(1);
            }
            R(Bait) if r.points >= t[1] as usize => {
                self.allies[j].runtime.points -= t[1] as usize;
                self.follow(j, |v| {
                    v.strike(j, k, t[0], 10., Follow);
                });
            }
            R(Soulsteel) if i == j && self.allies[i].fx.get(Focus) > 0. && self.random() < t[2] => {
                self.follow(i, |v| {
                    v.strike(i, k, t[3], 10., Follow);
                    v.freeze(i, k, t[4], t[5]);
                })
            }
            R(Assist) if i != j && r.charges > 0 && c.action == Skill => {
                self.allies[j].runtime.charges -= 1;
                self.follow(j, |v| v.aoe(j, u.enhanced[0], 10., Follow));
            }
            R(Syncopation) if c.action == Basic && self.allies[i].fx.get(ChorusHit) > 0. => {
                self.strike(j, k, z[2], 0., Extra);
            }
            R(Merit) if r.partner == Some(i) && r.points >= s[3] as usize && c.action == Skill => {
                self.allies[j].runtime.points -= s[3] as usize;
                self.refund(1);
                let mask = self.allies[i].attack_targets;
                self.execute_copy(c);
                self.allies[i].attack_targets = mask;
            }
            _ => (),
        }
    }
    fn execute_copy(&mut self, c: Choice) {
        let i = c.actor;
        if c.serial != 0 && self.enemies[c.target].hp <= 0. {
            return;
        }
        if let R(rule) = self.job.team[i].kit {
            self.execute_rule(rule, c, 0.);
        } else {
            self.attack(c);
        }
    }
    pub(super) fn crimson_gain(&mut self, i: usize, k: usize, count: usize) {
        let u = &self.job.team[i];
        let added = count.min((u.cap - self.allies[i].energy).max(0.) as usize);
        self.flat_gain(i, added as f64);
        let r = &mut self.allies[i].runtime;
        r.points = (r.points + count - added).min(u.trace[0][1] as usize);
        if added > 0 {
            self.apply(
                E(k),
                Rime,
                self.enemies[k].fx.get(Rime) + added as f64,
                99.,
                i,
                Cause::Talent,
            );
        }
    }
    pub(crate) fn dream_credit(&mut self, mask: u8) {
        if let Some(j) = self.owner(Crimson) {
            let target = self
                .group()
                .into_iter()
                .filter(|k| mask & (1 << k) != 0)
                .max_by(|&a, &b| {
                    self.enemies[a]
                        .fx
                        .get(Rime)
                        .total_cmp(&self.enemies[b].fx.get(Rime))
                })
                .or_else(|| self.primary());
            if let Some(k) = target {
                self.crimson_gain(j, k, 1);
            }
        }
    }
    pub(crate) fn after_rule(&mut self, c: Choice, mask: u8, fee: usize, damage: f64) {
        let i = c.actor;
        // Player interactions are part of one turn but still pay SP.
        let interaction = self.job.team[i].kit == R(Stream) && c.action == Skill;
        if !interaction {
            self.fortune_bonus(i, mask, fee > 0);
            self.toast_event(i, mask != 0, false);
        }
        self.attack_credit(i, mask, false);
        if self.negative_event && !(self.job.team[i].kit == R(Crimson) && c.action == Ult) {
            self.dream_credit(mask);
        }
        for j in self.living().collect::<Vec<_>>() {
            let u = &self.job.team[j];
            let [_, s, z, t] = &u.params;
            let r = self.allies[j].runtime.clone();
            if interaction && !matches!(u.kit, R(Porter | Gems)) {
                continue;
            }
            match u.kit {
                R(Gems) if fee > 0 => {
                    self.allies[j].runtime.points = (r.points + fee).min(t[5] as usize);
                    self.apply(A(i), Harmony, t[2], 2., j, Cause::Talent);
                }
                R(Porter) if fee > 0 => {
                    self.gain(j, t[0] * fee as f64);
                    self.allies[j].runtime.points =
                        (r.points + fee).min(z[4] as usize - z[0] as usize);
                }
                R(Recollection) if i == j && c.action == Basic => {
                    self.flat_gain(j, if r.phase > 0 { s[2] } else { t[0] })
                }
                R(Coreflame)
                    if i != j
                        && r.phase == 0
                        && matches!(c.action, Skill | Ult)
                        && (c.serial == 0 && c.target == j
                            || self.job.team[i].shapes[c.action as usize] == Shape::Team) =>
                {
                    self.flat_gain(j, 1.)
                }
                R(Recollection) if j != i && r.flags & (1 << i) == 0 => {
                    self.allies[j].runtime.flags |= 1 << i;
                    self.flat_gain(j, t[0]);
                }
                R(Resonance) if c.action == Ult && j != i => {
                    self.allies[j].runtime.points += t[0] as usize
                }
                R(Oracle)
                    if c.action == Ult
                        && j != i
                        && r.flags & (1 << i) == 0
                        && self.allies[j].fx.get(Synergy) > 0. =>
                {
                    self.allies[j].runtime.flags |= 1 << i;
                    self.follow(j, |v| v.aoe(j, t[0] * v.hp_scale(j), 10., Follow));
                }
                R(Patron) if j != i => self.allies[j].runtime.bank += damage * t[1],
                R(Bow) if c.action != Ult && !(i == j && c.action == Skill) && r.charges > 0 => {
                    self.allies[j].runtime.charges -= 1;
                    if r.charges == 1 {
                        for a in 0..self.allies.len() {
                            self.remove(A(a), Courage, Change::Expire);
                        }
                    }
                }
                R(Magma) if i == j => self.team_shield(j, u.armor * t[0] + t[3], t[1], 1.),
                R(Beauty) if i == j && mask != 0 => {
                    self.gain(j, t[0] * mask.count_ones() as f64);
                    let n = (r.points + mask.count_ones() as usize).min(t[2] as usize);
                    self.allies[j].runtime.points = n;
                    self.apply(A(j), Focus, n as f64 * t[1], 99., j, Cause::Talent);
                }
                R(Implant) if i == j && mask != 0 => {
                    for k in 0..self.enemies.len() {
                        if mask & (1 << k) != 0 && self.chance(i, k, t[3]) {
                            match (self.random() * 3.) as usize {
                                0 => self.apply(E(k), Weak, t[1], t[4], i, Cause::Talent),
                                1 => self.apply(E(k), Slow, t[2], t[4], i, Cause::Talent),
                                _ => self.apply(E(k), Endurance, t[0], t[4], i, Cause::Talent),
                            }
                        }
                    }
                }
                R(Vixen) if r.bank >= t[2] => {
                    self.allies[j].runtime.bank -= t[2];
                    self.follow(j, |v| v.aoe(j, t[0], 10., Follow));
                    self.gain(j, 5.);
                    if u.rank >= 1 {
                        self.show(self.punch_count(), Some(j), false);
                    }
                }
                R(Learning) if c.action == Ult && r.pearl_ready && r.partner == Some(i) => {
                    self.allies[j].runtime.pearl_ready = false;
                    self.gain(j, u.trace[2][0]);
                }
                R(Wish) if j == i && c.action != Ult => self.flat_gain(j, t[0]),
                R(Fever) if r.partner == Some(i) && c.action != Ult => {
                    self.allies[j].runtime.phase = r.phase.saturating_sub(1)
                }
                R(Fortune) if i == j && c.action == Basic && r.phase > 0 => {
                    self.add_jokes(s[2] as usize)
                }
                _ => (),
            }
            if mask != 0 {
                self.assist_attack(c, mask, j);
            }
            self.charged_follow(j);
        }
    }
}
impl State<'_> {
    pub(crate) fn transfer_crimson(&mut self) {
        let Some(i) = self.owner(Crimson) else {
            return;
        };
        let missing =
            self.allies[i].energy - self.enemies.iter().map(|e| e.fx.get(Rime)).sum::<f64>();
        self.place_crimson(i, missing);
    }
    // During the ultimate energy has already been spent. Carry only marks
    // left on fallen targets, including those defeated by the splash.
    pub(super) fn move_slash_marks(&mut self, i: usize) {
        let mut pending = 0.;
        for k in 0..self.enemies.len() {
            let marks = self.enemies[k].fx.get(Rime);
            if self.enemies[k].hp <= 0. && marks > 0. {
                pending += marks;
                self.remove(E(k), Rime, Change::Transfer);
            }
        }
        self.place_crimson(i, pending);
    }
    fn place_crimson(&mut self, i: usize, missing: f64) {
        if missing <= 0. {
            return;
        }
        if let Some(k) = self.group().into_iter().max_by(|&a, &b| {
            self.enemies[a]
                .fx
                .get(Rime)
                .total_cmp(&self.enemies[b].fx.get(Rime))
                .then_with(|| self.enemies[a].hp.total_cmp(&self.enemies[b].hp))
        }) {
            self.apply(
                E(k),
                Rime,
                self.enemies[k].fx.get(Rime) + missing,
                99.,
                i,
                Cause::Talent,
            );
        }
    }
}
