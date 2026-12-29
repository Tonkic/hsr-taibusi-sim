//! Team reactions consume a completed attack's live target mask. Extras do
//! not dispatch a second attack, and a heat proc is not a new party show.
use super::*;
impl State<'_> {
    pub(super) fn fortune_bonus(&mut self, i: usize, mask: u8, paid: bool) {
        let Some(j) = self.owner(Fortune) else {
            return;
        };
        if mask == 0 || self.award_count(j) == 0 {
            return;
        }
        let mut targets = [0; 5];
        let mut len = 0;
        for (k, e) in self.enemies.iter().enumerate() {
            if e.hp > 0. && mask & (1 << k) != 0 {
                targets[len] = k;
                len += 1;
            }
        }
        if len == 0 {
            return;
        }
        let rating = self.elation_rating(i);
        let factor = if self.show_power() {
            1.4
        } else if self.spectacle().is_some() {
            1.2
        } else {
            1.
        };
        let ratio =
            self.job.team[j].params[3][0] * factor * (1. + rating.max(self.elation_rating(j)))
                / (1. + rating);
        for _ in 0..=usize::from(paid) {
            let k = targets[(self.random() * len as f64) as usize];
            self.scaled_joy_extra(i, k, ratio, self.award_count(i));
        }
    }
    pub(super) fn heat(&mut self, i: usize, n: usize) {
        let u = &self.job.team[i];
        let t = &u.params[3];
        let r = &mut self.allies[i].runtime;
        let cap = t[3] as usize + if u.rank >= 2 { 20 } else { 0 };
        r.points = (r.points + n).min(cap);
    }
    pub(super) fn toast_event(&mut self, i: usize, hit: bool, show: bool) {
        let Some(j) = self.owner(Toast).filter(|&j| j != i) else {
            return;
        };
        let u = &self.job.team[j];
        if hit {
            let up = self.spectacle().is_some();
            let count = self.cast().len();
            let solo = count == 1 || (up && count == 2);
            let extra = if solo && up {
                if self.show_power() {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            self.heat(j, 1 + extra);
            self.add_jokes(1);
            if solo {
                self.award(j, u.trace[1][1] as usize);
                self.add_jokes(u.trace[1][3] as usize + extra);
                self.allies[j].runtime.summer_speed = true;
            }
        }
        let x = &u.trace[2];
        if !show && self.allies[j].runtime.cheers < x[4] as usize {
            self.allies[j].runtime.cheers += 1;
            self.team_fx(j, Midsummer, x[1], x[2]);
            self.heat(j, x[3] as usize);
        }
    }
    pub(crate) fn settle_heat(&mut self) {
        let Some(i) = self.owner(Toast) else {
            return;
        };
        let u = &self.job.team[i];
        let t = &u.params[3];
        let limit = match u.rank {
            0 => 1,
            1 => 3,
            _ => 5,
        };
        while self.allies[i].runtime.heat_procs < limit
            && self.allies[i].runtime.points
                >= (self.allies[i].runtime.heat_procs + 1) * t[0] as usize
            && !self.group().is_empty()
        {
            self.allies[i].runtime.heat_procs += 1;
            self.show(t[4] as usize, Some(i), false);
            self.allies[i].runtime.charges = 1;
        }
    }
}
