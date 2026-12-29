//! Model 4 conditional gear. All parameters are ratios in the snapshot.
use super::*;
impl State<'_> {
    pub(super) fn gear_open(&mut self) {
        for i in 0..self.allies.len() {
            let u = &self.job.team[i];
            let p = &u.cp;
            match u.card {
                23063 => {
                    self.pull(i, p[1]);
                    self.apply(A(i), NewVoice, p[2], p[3], i, Cause::Card);
                }
                23054 => self.apply(A(i), Lucky, 1., p[3], i, Cause::Card),
                23057 => self.allies[i].runtime.galaxy_basics = p[3] as usize,
                23062 => self.apply(A(i), Spotlight, p[4], p[3], i, Cause::Card),
                _ => (),
            }
        }
        for i in 0..self.allies.len() {
            self.rating_gate(i);
            if let Some(x) = self.job.team[i].set(329) {
                if self.elation_rating(i) + 1e-9 >= x[1] {
                    self.pull(i, x[2]);
                }
            }
        }
    }
    pub(super) fn rating_gate(&mut self, i: usize) {
        if let Some(x) = self.job.team[i].set(325) {
            let total = self.elation_rating(i) + 1e-9;
            let add = if total >= x[2] {
                x[4]
            } else if total >= x[1] {
                x[3]
            } else {
                0.
            };
            let r = &mut self.allies[i].runtime;
            r.gate_cd = r.gate_cd.max(add);
        }
    }
    pub(super) fn gear_turn(&mut self, i: usize) {
        let u = &self.job.team[i];
        let r = &mut self.allies[i].runtime;
        r.paid = 0;
        if u.card == 23059 && r.charged_wave != Some(self.wave) {
            r.charged_wave = Some(self.wave);
            self.flat_gain(i, u.cp[1]);
        }
        self.rating_gate(i);
    }
    pub(crate) fn gear_before(&mut self, c: Choice, fee: usize) {
        let i = c.actor;
        let u = &self.job.team[i];
        let p = &u.cp;
        let spent = fee;
        let r = &mut self.allies[i].runtime;
        if u.card == 23053 && spent > 0 {
            r.paid += spent;
            r.paid_total = (r.paid_total + spent).min(p[4] as usize);
            r.broadcast |= r.paid >= p[6] as usize;
        }
        if c.action == Ult {
            match u.card {
                23057 if r.galaxy_basics >= p[3] as usize && u.self_only(c) => {
                    r.galaxy_basics = 0;
                    self.add_jokes(p[2] as usize);
                }
                23054 if support(u.shapes[Ult as usize]) => {
                    self.apply(A(i), Lucky, 1., p[3], i, Cause::Card);
                }
                23062 => self.apply(A(i), Spotlight, p[4], p[3], i, Cause::Card),
                _ => (),
            }
        }
        if c.target != i
            && c.target < self.allies.len()
            && matches!(u.shapes[c.action as usize], Shape::Ally | Shape::Other)
            && matches!(c.action, Skill | Ult)
        {
            if u.four == 133 {
                let x = u.suit();
                self.apply(A(c.target), DreamStage, x[0], x[1], i, Cause::Set);
                if self.award_count(i) >= x[2] as usize {
                    for j in self.living().collect::<Vec<_>>() {
                        self.apply(A(j), ActorCd, x[3], x[4], i, Cause::Set);
                    }
                }
            }
            if c.action == Skill
                && u.card == 23065
                && self.allies[i].turns >= self.allies[i].runtime.ready_turn
            {
                self.allies[i].runtime.ready_turn = self.allies[i].turns + 2;
                self.allies[i].runtime.blessing = true;
                self.add_jokes(p[1] as usize);
            }
        }
    }
    pub(crate) fn gear_after(&mut self, c: Choice, mask: u8) {
        let i = c.actor;
        let u = &self.job.team[i];
        let p = &u.cp;
        match (u.card, c.action) {
            // The same basic can resume on another wave. Credit its completion once.
            (23057, Basic) if self.allies[i].runtime.silver_cursor == 0 => {
                let r = &mut self.allies[i].runtime;
                r.galaxy_basics = (r.galaxy_basics + 1).min(p[3] as usize);
            }
            (23063, Ult) => self.refund(1),
            (23008, Ult) => {
                for j in self.living().collect::<Vec<_>>() {
                    self.apply(A(j), Coffin, p[1], 1., i, Cause::Card);
                }
            }
            (22007, Ult) => {
                for j in self.living().collect::<Vec<_>>() {
                    self.apply(A(j), GoodShow, p[1], p[2], i, Cause::Card);
                }
            }
            (23067, Ult) => {
                self.apply(A(i), Melody, p[2], p[3], i, Cause::Card);
                for j in self.living().collect::<Vec<_>>() {
                    self.pull(j, p[1]);
                }
            }
            _ => (),
        }
        if u.card == 23008 {
            self.gain(i, p[2] * p[3].min(mask.count_ones() as f64));
        }
        if u.card == 23059 && c.action == Skill {
            self.furnace_mark(i, mask);
        }
        if u.four == 132
            && self
                .enemies
                .iter()
                .enumerate()
                .any(|(k, e)| mask & (1 << k) != 0 && e.fx.get(Weak) > 0.)
        {
            let x = u.suit();
            for j in self.living().collect::<Vec<_>>() {
                self.apply(A(j), Ignition, x[2], x[1], i, Cause::Set);
            }
        }
        if u.four == 127 && c.action != Ult {
            let r = &self.allies[i].runtime;
            let hero = match u.kit {
                R(Fever) => r.charges > 0,
                R(Mem | Weaver | Newbud | Midnight | Ocean) => r.clock.is_some(),
                _ => false,
            };
            self.allies[i].runtime.hero = hero;
            self.allies[i].hp = self.allies[i].hp.min(self.max_hp(i));
        }
    }
    pub(super) fn furnace_mark(&mut self, i: usize, mask: u8) {
        let p = &self.job.team[i].cp;
        for k in self.group() {
            if mask & (1 << k) != 0 {
                self.apply(E(k), FurnaceMark, p[3], p[2], i, Cause::Card);
            }
        }
    }
    pub(super) fn gear_show(&mut self, i: usize) {
        let u = &self.job.team[i];
        let p = &u.cp;
        let r = &mut self.allies[i].runtime;
        r.show_count += 1;
        r.performing = true;
        match u.card {
            21064 | 23058 => {
                for k in self.group() {
                    self.apply(
                        E(k),
                        if u.card == 21064 {
                            Mushroom
                        } else {
                            FlowerSeason
                        },
                        p[1],
                        p[2],
                        i,
                        Cause::Card,
                    );
                }
            }
            23055 if u.kit == R(Learning) => {
                for k in self.group() {
                    self.apply(E(k), PearlMark, p[3], p[2], i, Cause::Card);
                }
                self.flat_gain(i, p[1]);
                self.team_heal(i, u.armor * p[4]);
            }
            _ => (),
        }
    }
}
