//! Certified Banger batches age at the end of the owner's natural turn.
//! Fractions from sharing are combined before conversion to the public counter.
use super::*;
impl State<'_> {
    pub(super) fn award(&mut self, i: usize, n: usize) {
        if n == 0 {
            return;
        }
        let mut amount = n as f64;
        if matches!(
            self.job.team[i].kit,
            R(Learning | Fortune | Punchline | Stream | Wish)
        ) {
            if let Some(fox) = self.owner(Vixen) {
                let v = &self.job.team[fox];
                let share = amount * v.trace[0][4];
                amount -= share;
                self.credit_award(fox, share * if v.rank >= 2 { 1.5 } else { 1. }, true);
            }
        }
        self.credit_award(i, amount, true);
    }
    // Initial grants and energy-derived batches must not mint energy again.
    pub(super) fn credit_award(&mut self, i: usize, n: f64, convert: bool) {
        if n <= 0. {
            return;
        }
        let u = &self.job.team[i];
        let up = self.spectacle().is_some();
        let r = &mut self.allies[i].runtime;
        if u.kit == R(Learning) {
            let t = &u.params[3];
            r.bank = (r.bank + n * t[4]).min((t[2] + if up { 25. } else { 0. }) * t[4]);
            return;
        }
        let ttl = 2 + usize::from(
            matches!(u.kit, R(Fortune | Toast)) || (u.kit == R(Vixen) && u.rank >= 6),
        );
        r.awards.push((n, ttl));
        r.applause = r.awards.iter().map(|x| x.0).sum::<f64>() as usize;
        if u.kit == R(Vixen) {
            if up {
                r.overflow_award += n;
            }
            if convert {
                r.converting = true;
                self.gain(i, n.min(100.));
                self.allies[i].runtime.converting = false;
            }
        } else if up && u.kit == R(Highscore) {
            self.add_score(i, n * if self.show_power() { 0.4 } else { 0.2 });
        }
    }
    pub(crate) fn expire_awards(&mut self, i: usize) {
        let r = &mut self.allies[i].runtime;
        if r.awards.is_empty() {
            return;
        }
        for (_, turns) in r.awards.iter_mut().take(r.aging_batches) {
            *turns = turns.saturating_sub(1);
        }
        r.aging_batches = 0;
        let mut expired = 0.;
        r.awards.retain(|&(amount, turns)| {
            if turns == 0 {
                expired += amount;
            }
            turns > 0
        });
        r.applause = r.awards.iter().map(|x| x.0).sum::<f64>() as usize;
        if expired > 0. {
            if let Some(fox) = self.owner(Vixen).filter(|&j| j != i) {
                let v = &self.job.team[fox];
                self.credit_award(
                    fox,
                    expired * (v.trace[2][0] + if v.rank >= 2 { 0.5 } else { 0. }),
                    true,
                );
            }
        }
    }
}
