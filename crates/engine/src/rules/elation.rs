//! TeamLab elation.ts: natural shows spend the pool, fixed shows do not.
use super::*;
impl State<'_> {
    // 151131: HP already lost is not damage a second time. Only a new
    // health bar (or the E6 entry floor) can lower current HP here.
    pub(crate) fn debt_parameters(&self) -> Option<(f64, f64, f64, f64)> {
        if self.job.model != 4 {
            return None;
        }
        let u = &self.job.team[self.owner(Wish)?];
        let x = &u.enhanced;
        Some((x[2], x[3], x[4], if u.rank >= 6 { 0.2 } else { 0. }))
    }
    pub(crate) fn debt_on_entry(&self, previous: f64, maximum: f64) -> f64 {
        self.debt_parameters().map_or(0., |(_, _, carry, floor)| {
            previous.min(maximum * carry).max(maximum * floor)
        })
    }
    pub(super) fn cast(&self) -> Vec<usize> {
        let mut v: Vec<_> = self
            .living()
            .filter(|&i| self.job.team[i].path == star_domain::Path::Elation)
            .collect();
        v.sort_by_key(|&i| match self.job.team[i].kit {
            R(Learning) => 104,
            R(Fortune) => 116,
            R(Punchline) => 120,
            R(Stream) => 144,
            R(Vixen) => 146,
            R(Toast) => 156,
            R(Highscore) => 999,
            _ => 1000,
        });
        v
    }
    fn aha_interval(&self) -> f64 {
        let cast = self.cast();
        let mut speeds: Vec<_> = cast.iter().map(|&i| self.speed(i)).collect();
        speeds.sort_by(|a, b| b.total_cmp(a));
        let base = cast
            .iter()
            .find(|&&i| self.job.team[i].kit == R(Wish))
            .map_or(80., |&i| self.job.team[i].base_spd);
        let base = base
            + self
                .owner(Toast)
                .filter(|&i| self.allies[i].runtime.summer_speed)
                .map_or(0., |i| self.job.team[i].trace[1][2]);
        GAUGE
            / (base
                + speeds
                    .iter()
                    .enumerate()
                    .map(|(k, v)| v * 0.2 / (1 << k) as f64)
                    .sum::<f64>())
    }
    // Changing a participant's speed preserves the distance already covered.
    pub(crate) fn sync_aha_clock(&mut self) {
        let Some(at) = self.aha_at else {
            return;
        };
        if self.punchlines == 0 {
            self.aha_at = None;
            return;
        }
        let period = self.aha_interval();
        if self.aha_period > 0. && self.aha_period != period {
            self.aha_at = Some(self.av + (at - self.av).max(0.) * period / self.aha_period);
        }
        self.aha_period = period;
    }
    pub(crate) fn next_extra_turn(&mut self) -> bool {
        if self.extra_turn.is_some() || self.end != End::Playing {
            return false;
        }
        // Never split an in-progress interaction sequence in two.
        if self
            .active
            .is_some_and(|i| self.job.team[i].kit == R(Stream) && self.allies[i].runtime.phase > 0)
        {
            return false;
        }
        while let Some((i, punch, award)) = self.pending_turns.pop_front() {
            if self.allies[i].hp <= 0. {
                continue;
            }
            self.extra_turn = Some((self.active.replace(i), punch, award));
            if let Some(j) = self.owner(Highscore).filter(|_| punch > 0) {
                self.add_score(j, punch as f64);
            }
            self.allies[i].runtime.paid = 0;
            return true;
        }
        false
    }
    pub(crate) fn finish_extra_turn(&mut self, i: usize) {
        if let Some((resume, punch, award)) = self.extra_turn.take() {
            self.active = resume.filter(|&j| self.allies[j].hp > 0.);
            if punch > 0 && self.spectacle().is_some() {
                let divisor = if self.show_power() { 5 } else { 10 };
                self.award(i, award / divisor);
                self.add_jokes(punch / divisor);
            }
        }
    }
    pub fn in_extra_turn(&self, i: usize) -> bool {
        self.extra_turn.is_some() && self.active == Some(i)
    }
    pub fn punch_count(&self) -> usize {
        self.punchlines + self.extra_turn.map_or(0, |x| x.1)
    }
    pub fn award_count(&self, i: usize) -> usize {
        let u = &self.job.team[i];
        let r = &self.allies[i].runtime;
        let bonus = if self.active == Some(i) {
            self.extra_turn.map_or(0, |x| x.2)
        } else {
            0
        };
        bonus
            + if u.kit == R(Learning) {
                (r.bank / u.params[3][4].max(1.)) as usize
            } else {
                r.applause
            }
    }
    pub(super) fn add_score(&mut self, i: usize, amount: f64) {
        self.flat_gain(i, amount);
        let u = &self.job.team[i];
        let r = &mut self.allies[i].runtime;
        if u.rank >= 2 && r.phase > 0 {
            r.score_total += amount;
            while r.extra_turns < 10 && r.score_total >= 120. * (r.extra_turns + 1) as f64 {
                r.phase += 1;
                r.extra_turns += 1;
                self.pending_turns.push_back((i, 0, 0));
            }
        }
    }
    pub(crate) fn add_jokes(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let start = self.punchlines;
        self.punchlines += n;
        for a in &mut self.allies {
            a.runtime.accumulated_punch += n;
        }
        if start == 0 {
            self.aha_period = self.aha_interval();
            self.aha_at = Some(self.av + self.aha_period);
        }
        for i in self.cast() {
            match self.job.team[i].kit {
                R(Highscore) => self.add_score(i, n as f64),
                R(Wish) => {
                    let t = &self.job.team[i].params[3];
                    if start < t[1] as usize && self.punchlines >= t[1] as usize {
                        self.flat_gain(i, t[2]);
                        self.team_fx(i, JokeGate, t[8], t[9]);
                    }
                }
                _ => (),
            }
        }
    }
    // This is base damage, not an ATK ratio. Ordinary damage bonuses do not apply.
    pub(super) fn scaled_joy_extra(&mut self, i: usize, k: usize, ratio: f64, p: usize) {
        let parent = std::mem::replace(&mut self.cause, Extra);
        self.joy(i, k, ratio, p, 0.);
        self.cause = parent;
    }
    pub(super) fn joy(&mut self, i: usize, k: usize, ratio: f64, p: usize, cut: f64) {
        let n = p as f64;
        self.rating_gate(i);
        let mut amp = 0.;
        for j in self.living() {
            let v = &self.job.team[j];
            amp += match v.kit {
                R(Fortune) if v.rank >= 6 => 0.25,
                R(Learning) if v.rank >= 2 => 0.15,
                R(Wish) if v.rank >= 1 => 0.15,
                _ => 0.,
            };
        }
        let u = &self.job.team[i];
        if u.rank >= 6 {
            amp += match u.kit {
                R(Highscore) if self.cause == Basic && self.allies[i].runtime.phase > 0 => 0.5,
                R(Vixen) => 0.15 + (self.award_count(i) / 100).min(10) as f64 * 0.02,
                R(Toast) => 0.25,
                _ => 0.,
            };
        }
        let n = n + if u.kit == R(Wish) && u.rank >= 4 {
            self.living()
                .filter(|j| *j != i)
                .map(|j| self.award_count(j))
                .sum::<usize>() as f64
        } else {
            0.
        };
        let base = 7535.1066
            * ratio
            * (1. + amp)
            * (1. + self.elation_rating(i))
            * (1. + 5. * n / (n + 240.));
        self.scaled_strike(i, k, base, cut, self.cause, true);
    }
    pub(super) fn joy_group(&mut self, i: usize, p: usize, first: f64, n: usize, ratio: f64) {
        let kit = self.job.team[i].kit;
        let (main_cut, bounce_cut) = match (kit, self.allies[i].runtime.performing) {
            (R(Stream), true) => (20. / 3., 5. / 3.),
            (R(Highscore), true) => (0., 10.),
            (R(Punchline), true) => (20., 0.),
            (R(Toast), true) if self.allies[i].runtime.charges == 0 => (10., 10. / 3.),
            (R(Wish), _) if self.cause != Ult => (10., 0.),
            (R(Stream | Highscore), false) => (0., 5.),
            _ => (20., 5.),
        };
        if first > 0. {
            for k in self.group() {
                self.joy(i, k, first, p, main_cut);
            }
        }
        for _ in 0..n.min(100) {
            let g = self.group();
            if g.is_empty() {
                break;
            }
            let k = g[(self.random() * g.len() as f64) as usize];
            self.joy(i, k, ratio, p, bounce_cut);
        }
    }
    pub(super) fn show(&mut self, n: usize, only: Option<usize>, natural: bool) {
        if only.is_none() {
            self.interrupt_rehearsal();
        }
        let cast = self.cast();
        let show_start = self.damage - self.true_damage;
        // The pool remains visible to combat buffs until the whole show ends.
        let old = self.cause;
        self.cause = Follow;
        for &i in &cast {
            if only.is_some_and(|j| j != i) {
                continue;
            }
            let u = &self.job.team[i];
            let x = &u.enhanced;
            let r = self.allies[i].runtime.clone();
            let before = self.damage;
            let parent = std::mem::take(&mut self.impacts);
            let prev = std::mem::take(&mut self.allies[i].attack_targets);
            let parent_negative = std::mem::take(&mut self.negative_event);
            self.gear_show(i);
            match u.kit {
                R(Stream) => {
                    let factor = if self.show_power() {
                        2.2
                    } else if self.spectacle().is_some() {
                        1.5
                    } else {
                        1.
                    };
                    self.joy_group(
                        i,
                        n,
                        x[3] * factor,
                        x[4] as usize + if u.rank >= 6 { n.min(20) } else { 0 },
                        x[2] * factor,
                    );
                    self.allies[i].runtime.charges += x[5] as usize;
                }
                R(Fortune) => {
                    let factor = if u.rank >= 6 { 2. } else { 1. };
                    self.joy_group(i, n, x[0] * factor, x[4] as usize, x[5] * factor);
                    for k in self.group() {
                        self.apply(E(k), Exposed, x[2], x[3], i, Cause::Talent);
                    }
                    self.refund(1);
                }
                R(Punchline) => {
                    self.joy_group(i, n, 0., x[0] as usize, x[1]);
                    self.joy_group(i, n, x[2] / self.group().len().max(1) as f64, 0, 0.);
                }
                R(Learning) => {
                    for a in &mut self.allies {
                        a.runtime.aesthetics = true;
                    }
                }
                R(Vixen) => {
                    self.joy_group(i, n, x[1], 0, 0.);
                    self.award(
                        i,
                        x[0] as usize
                            + if u.rank >= 1 {
                                u.params[3][3] as usize
                            } else {
                                0
                            },
                    );
                }
                R(Highscore) => {
                    if r.phase > 0 && only.is_none() {
                        self.joy_group(
                            i,
                            if u.rank >= 4 { 6 * n } else { n },
                            0.,
                            x[10] as usize,
                            x[9],
                        );
                        self.allies[i].runtime.loot_chance = 1.;
                    } else {
                        self.add_score(i, x[8]);
                    }
                    let tr = &u.trace[1];
                    if n as f64 >= tr[0] {
                        self.add_score(i, if n as f64 >= tr[1] { tr[1] } else { tr[0] });
                    }
                }
                R(Toast) => {
                    if r.charges > 0 && only.is_none() {
                        self.joy_group(i, n, x[3], x[5] as usize, x[6]);
                        self.joy_group(i, n, 0., r.points, x[4]);
                        self.allies[i].runtime.points = 0;
                        self.allies[i].runtime.charges = 0;
                        self.allies[i].runtime.heat_procs = 0;
                    } else {
                        self.joy_group(i, n, x[0], x[1] as usize, x[2]);
                    }
                    if u.rank >= 2 {
                        self.heat(i, 4);
                    }
                }
                R(Wish) => {
                    self.joy_group(i, n, x[0], 0, 0.);
                    self.flat_gain(i, u.params[3][0]);
                    let group = self.group();
                    let amount = (self.damage - self.true_damage - show_start).max(0.)
                        * x[1]
                        * if u.rank >= 4 { 1.25 } else { 1. }
                        / group.len().max(1) as f64;
                    for k in group {
                        self.deal_true(k, amount, i);
                    }
                }
                _ => (),
            }
            if let Some(j) = self.owner(Punchline) {
                self.allies[j].runtime.points += self.job.team[j].trace[2][0] as usize;
            }
            self.gain(i, 5.);
            self.follow_charge(i);
            self.finish_negative_event(i, parent_negative);
            self.allies[i].runtime.performing = false;
            self.chorus_attack(i);
            self.refresh();
            self.allies[i].attack_targets = prev;
            if self.damage > before {
                self.note(Motion::Follow(i, 0), self.damage - before);
            }
            self.impacts = parent;
        }
        if only.is_none() {
            if let Some(i) = self.owner(Toast) {
                self.allies[i].runtime.summer_speed = false;
            }
            let payout = if natural {
                std::mem::take(&mut self.punchlines)
            } else {
                n
            };
            for i in cast {
                self.award(i, payout);
            }
            if natural && self.spectacle().is_some() {
                self.add_jokes(payout / 10);
            }
            if let Some(i) = self.owner(Stream) {
                let rank = self.job.team[i].rank;
                if rank >= 1 {
                    self.add_jokes(5);
                }
                if rank >= 2 {
                    self.allies[i].runtime.charges += 2;
                    self.pending_turns.push_back((i, 0, 0));
                }
            }
        }
        self.cause = old;
    }
    pub(super) fn pearl(&mut self, i: usize, h: f64) {
        self.team_heal(i, h);
        let low = self.living().min_by(|&a, &b| {
            (self.allies[a].hp / self.max_hp(a)).total_cmp(&(self.allies[b].hp / self.max_hp(b)))
        });
        if let Some(j) = low {
            self.heal(i, j, h, Some(Skill));
        }
    }
    // The description gives directions, not drop rates. Approximate with a
    // base weight of one plus the missing resource fraction (never a ban).
    fn loot_kind(&mut self, i: usize) -> usize {
        let sp = f64::from(self.sp) / f64::from(self.sp_cap().max(1));
        let score = self.allies[i].energy / self.job.team[i].cap.max(1.);
        let bomb = 2. - sp.clamp(0., 1.);
        let beans = 2. - score.clamp(0., 1.);
        let roll = self.random() * (1. + bomb + beans);
        if roll < 1. {
            0
        } else if roll < 1. + bomb {
            1
        } else {
            2
        }
    }
    // A box is an independent split elation hit, not another basic attack.
    fn loot_box(&mut self, i: usize, p: usize) {
        let targets = self.group();
        if targets.is_empty() {
            return;
        }
        let z = &self.job.team[i].params[2];
        let kind = self.loot_kind(i);
        self.allies[i].runtime.loot_rewards[kind] += 1;
        let before = self.damage;
        let mask = self.allies[i].attack_targets;
        let ratio = z[2] / targets.len() as f64;
        for k in targets {
            self.scaled_joy_extra(i, k, ratio, p);
        }
        self.allies[i].attack_targets = mask;
        match kind {
            0 => {
                if let Some(k) = self.primary() {
                    self.deal_true(k, (self.damage - before) * z[4], i);
                }
            }
            1 => self.refund(z[6] as i32),
            _ => self.add_jokes(z[5] as usize),
        }
    }
    // Roll the trigger once per spent point. An empty field delays the hit,
    // not the trigger: carry the award count through the wave transition.
    pub(crate) fn paid_boxes(&mut self, fee: usize) -> Option<(usize, usize, usize)> {
        if fee == 0 {
            return None;
        }
        let i = self.owner(Highscore)?;
        let p = self.award_count(i);
        if p == 0 || self.allies[i].runtime.phase == 0 {
            return None;
        }
        let mut waiting = 0;
        for _ in 0..fee {
            if self.random() < self.allies[i].runtime.loot_chance {
                self.allies[i].runtime.loot_chance *= self.job.team[i].params[2][3];
                if self.group().is_empty() {
                    waiting += 1;
                } else {
                    self.loot_box(i, p);
                }
            }
        }
        (waiting > 0).then_some((i, p, waiting))
    }
    pub(crate) fn incoming_boxes(&mut self, i: usize, p: usize, count: usize) {
        for _ in 0..count {
            if self.end != End::Playing || self.group().is_empty() {
                break;
            }
            let before = self.damage;
            self.loot_box(i, p);
            self.note(Motion::Follow(i, 0), self.damage - before);
            self.settle();
        }
    }
    fn extend_silver(&mut self, i: usize) {
        for batch in &mut self.allies[i].runtime.awards {
            batch.1 += 1;
        }
        for e in self.allies[i].fx.items.clone() {
            if e.turns < 99 && !matches!(e.key, FeastDef | SweepVuln) {
                self.extend(A(i), e.key, 1.);
            }
        }
    }
    pub(super) fn silver(&mut self, i: usize) {
        let u = &self.job.team[i];
        let x = &u.enhanced;
        let factor = 1. + (self.allies[i].energy / x[5]).floor().min(x[6]) * x[7];
        let p = self.award_count(i);
        // The cursor includes the 3 inserted loot boxes. The finisher is the
        // final step so a kill on the last bounce still leaves work to resume.
        let last = x[2] as usize + 3;
        let start = std::mem::take(&mut self.allies[i].runtime.silver_cursor);
        for step in start..=last {
            let g = self.group();
            if g.is_empty() {
                if self.wave + 1 < self.job.waves.len()
                    || self
                        .enemies
                        .iter()
                        .enumerate()
                        .any(|(j, e)| e.phase + 1 < self.monster(j).bars.len())
                {
                    self.allies[i].runtime.silver_cursor = step;
                    if start == 0 {
                        self.extend_silver(i);
                    }
                    self.pending_turns.push_front((i, 0, 0));
                    return;
                }
                break;
            }
            if step == last {
                break;
            }
            if matches!(step, 33 | 67 | 102) {
                self.allies[i].runtime.fixed_boxes += 1;
                self.loot_box(i, p);
                continue;
            }
            let k = g[(self.random() * g.len() as f64) as usize];
            let ratio = factor * x[0] / x[2];
            if p > 0 {
                self.joy(i, k, ratio, p, 0.);
            } else {
                self.strike(i, k, ratio, 0., Basic);
            }
        }
        let g = self.group();
        let end = factor * x[3] / g.len().max(1) as f64;
        for k in g {
            if p > 0 {
                self.joy(i, k, end, p, 10.);
            } else {
                self.strike(i, k, end, 10., Basic);
            }
        }
        if p > 0 {
            let mask = self.allies[i].attack_targets;
            for k in self.group() {
                if mask & (1 << k) != 0 {
                    self.scaled_joy_extra(i, k, u.params[3][2], p);
                }
            }
        }
        self.allies[i].runtime.phase -= 1;
        if self.allies[i].runtime.phase == 0 {
            self.allies[i].energy = if u.rank >= 1 {
                (self.allies[i].energy * u.params[2][4]).floor()
            } else {
                0.
            };
            self.allies[i].runtime.extra_turns = 0;
        }
    }
    pub(super) fn elation_action(&mut self, rule: Rule, c: Choice) {
        let i = c.actor;
        let k = c.target;
        let act = c.action;
        let skill = act == Skill;
        let u = &self.job.team[i];
        let [_, s, z, t] = &u.params;
        let r = self.allies[i].runtime.clone();
        let mut r = r;
        r.applause = self.award_count(i);
        let n = self.cast().len();
        match rule {
            Stream => {
                if skill {
                    if r.charges > 0 {
                        self.allies[i].runtime.charges -= 1;
                        if u.rank >= 2 {
                            let cd = (self.allies[i].fx.get(Prizes) + 0.1).min(0.4);
                            self.apply(A(i), Prizes, cd, 2., i, Cause::Soul);
                        }
                    }
                    self.allies[i].runtime.phase += 1;
                    let red = r.points < s[2] as usize
                        && (r.cooldown + 1 >= if r.first_prize_drawn { 7 } else { 3 }
                            || self.random() < s[1] / 100.);
                    if red {
                        self.allies[i].runtime.points += 1;
                        self.allies[i].runtime.first_prize_drawn = true;
                        self.allies[i].runtime.cooldown = 0;
                        self.refund(2);
                    } else if r.points < s[2] as usize {
                        self.allies[i].runtime.cooldown += 1;
                    }
                    let extra = if red && self.spectacle().is_some() {
                        (r.applause / 10).min(if self.show_power() { 12 } else { 8 })
                    } else {
                        0
                    };
                    self.add_jokes(if red { 2 + extra } else { 1 });
                } else {
                    let tr = &u.trace[1];
                    self.add_jokes(
                        z[0] as usize
                            + tr[n.clamp(1, 3) - 1] as usize
                            + if u.rank >= 4 { 5 } else { 0 },
                    );
                    if u.rank >= 4 {
                        self.apply(A(i), SparkCrit, 0.36, 3., i, Cause::Soul);
                    }
                    self.allies[i].runtime.charges += if n >= 3 { tr[5] } else { tr[4] } as usize;
                    self.aoe(i, z[1] + self.elation_rating(i) * z[2], 20., act);
                    if r.applause > 0 {
                        self.joy_group(i, r.applause, t[1], 0, 0.);
                    }
                }
            }
            Fortune => {
                if skill {
                    self.allies[i].runtime.phase = s[0] as usize;
                    self.add_jokes(s[2] as usize);
                } else {
                    self.add_jokes(z[0] as usize);
                    self.team_fx(i, Penetrate, z[1], z[2]);
                    self.show(z[3] as usize * if u.rank >= 1 { 2 } else { 1 }, None, false);
                    if self.spectacle().is_some() {
                        self.flat_gain(i, if self.show_power() { 30. } else { 12. });
                        self.add_jokes(10);
                    }
                }
            }
            Learning => {
                if skill {
                    self.award(i, s[0] as usize);
                    self.pearl(i, u.armor * s[1] + s[2]);
                } else {
                    self.award(i, z[2] as usize);
                    self.allies[i].runtime.partner = Some(k);
                    self.allies[i].runtime.charges = z[0] as usize;
                    self.allies[i].runtime.pearl_ready =
                        self.job.team[k].path == star_domain::Path::Elation;
                    if n >= 4 {
                        let scale = if u.rank >= 2 { 2 } else { 1 };
                        self.pending_turns.push_back((
                            k,
                            z[6] as usize * scale,
                            z[7] as usize * scale,
                        ));
                    } else {
                        self.pull(k, [0., z[3], z[4], z[5]][n]);
                    }
                    if u.rank >= 2 {
                        for j in self.cast() {
                            if j != i && j != k {
                                self.pull(j, z[5]);
                            }
                        }
                    }
                }
            }
            Punchline => {
                if skill {
                    self.aoe(i, s[0], 20., act);
                    self.award(i, s[1] as usize + r.points);
                    self.allies[i].runtime.points = 0;
                    if u.rank >= 1 {
                        self.allies[i].runtime.charges = (r.charges + 1).min(t[1] as usize);
                    }
                    let best = self
                        .living()
                        .map(|j| self.award_count(j))
                        .max()
                        .unwrap_or_default();
                    if self.award_count(i) > 0 {
                        for target in self.group() {
                            self.scaled_joy_extra(i, target, t[2], best);
                        }
                    }
                } else {
                    self.add_jokes(z[5] as usize);
                    if self.spectacle().is_some() {
                        self.team_fx(
                            i,
                            Ovation,
                            z[0] + if self.show_power() { 0.3 } else { 0.2 },
                            z[1],
                        );
                    } else {
                        self.apply(A(k), Ovation, z[0], z[1], i, Cause::Action(act));
                    }
                    if u.rank >= 2 {
                        self.apply(A(k), ResonantJoy, 0.12, 2., i, Cause::Soul);
                    }
                    if self.job.team[k].path == star_domain::Path::Elation {
                        self.award(k, z[3] as usize + r.charges * u.trace[2][0] as usize);
                        self.show(z[4] as usize, Some(k), false);
                    } else {
                        self.pull(k, z[2]);
                    }
                    self.allies[i].runtime.charges = 0;
                    self.refund(1);
                }
            }
            Vixen => {
                if skill {
                    self.add_jokes(s[3] as usize);
                    self.blast(i, k, s[0] * s[1], s[2], 20., act);
                    if r.applause > 0 {
                        let mask = self.allies[i].attack_targets;
                        for j in self.group() {
                            if mask & (1 << j) != 0 {
                                self.scaled_joy_extra(i, j, t[6], r.applause);
                            }
                        }
                    }
                } else {
                    let factor = if r.overflow_award >= u.cap {
                        self.allies[i].runtime.overflow_award -= u.cap;
                        if self.show_power() {
                            2.5
                        } else {
                            1.75
                        }
                    } else {
                        1.
                    };
                    let p = r.applause.max(u.cap as usize);
                    self.aoe(i, z[0] * factor, 20., act);
                    let hits = match self.group().len() {
                        1 => 9,
                        2 => 7,
                        _ => 6,
                    };
                    if r.applause > 0 {
                        for j in self.group() {
                            self.scaled_joy_extra(i, j, t[5] * factor, p);
                        }
                    }
                    for _ in 0..hits {
                        let group = self.group();
                        if group.is_empty() {
                            break;
                        }
                        let target = group[(self.random() * group.len() as f64) as usize];
                        self.strike(i, target, z[2] * factor, 5., act);
                        if r.applause > 0 {
                            self.scaled_joy_extra(i, target, t[7] * factor, p);
                        }
                    }
                    if u.rank >= 6 && r.points.is_multiple_of(4) {
                        self.gain(i, 120.);
                    }
                    self.allies[i].runtime.points += 1;
                }
            }
            Highscore => {
                if skill {
                    self.add_jokes(s[1] as usize);
                    self.aoe(i, s[0], 10., act);
                    if r.applause > 0 {
                        self.joy_group(i, r.applause, t[2], 0, 0.);
                    }
                } else {
                    self.allies[i].runtime.phase = z[5] as usize;
                    self.allies[i].runtime.score_total = self.allies[i].energy;
                    self.allies[i].runtime.extra_turns = 0;
                    self.allies[i].runtime.loot_chance = 1.;
                    if u.rank >= 2 {
                        self.extend_silver(i);
                    }
                    self.add_score(i, u.trace[2][0]);
                    self.pull(i, 1.);
                }
            }
            Wish => {
                if skill {
                    self.allies[i].runtime.partner = Some(k);
                    // The skill grants the title; the attack is a separate follow-up.
                    self.follow(i, |v| {
                        v.joy_group(i, v.award_count(i), s[1], 0, 0.);
                        let award = v.award_count(k);
                        for j in v.group() {
                            v.scaled_joy_extra(k, j, u.trace[0][0], award);
                        }
                    });
                    self.refund(u.trace[0][2] as i32);
                } else {
                    self.allies[i].runtime.wish_credit = false;
                    self.allies[i].runtime.phase = z[5] as usize;
                    if u.rank >= 6 && self.allies[i].ults == 0 {
                        self.add_jokes(100);
                        self.aha_at = Some(self.av);
                    } else if let Some(at) = self.aha_at {
                        self.aha_at = Some((at - z[4] * self.aha_interval()).max(self.av));
                    }
                    self.allies[i].ults += 1;
                    self.joy_group(i, self.award_count(i), z[1], z[2] as usize, z[3]);
                }
            }
            Toast => {
                let (heat, p) = if skill {
                    self.allies[i].runtime.cheers = 0;
                    if u.rank >= 4 {
                        self.team_fx(i, SummerIgnore, 0.18, 3.);
                    }
                    (s[1], s[2])
                } else {
                    self.apply(
                        A(i),
                        Momentum,
                        u.base_spd * z[3],
                        z[4],
                        i,
                        Cause::Action(act),
                    );
                    (z[1], z[2])
                };
                self.add_jokes(p as usize);
                self.aoe(
                    i,
                    if skill { s[0] } else { z[0] },
                    if skill { 10. } else { 20. },
                    act,
                );
                self.heat(i, heat as usize);
                if r.applause > 0 {
                    for target in self.group() {
                        self.scaled_joy_extra(
                            i,
                            target,
                            if skill { t[1] } else { t[2] },
                            r.applause,
                        );
                    }
                }
            }
            _ => unreachable!("non-elation skill"),
        }
    }
}
