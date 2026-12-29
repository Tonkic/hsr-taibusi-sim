//! Runtime conversion and separate damage buckets. Coefficients from the
//! original tree; percent points in the TeamLab references are ratios here.
use super::*;

#[derive(Default)]
pub(crate) struct Modifiers {
    pub bonus: f64,
    pub ignore: f64,
    pub pen: f64,
    pub vuln: f64,
    pub cd: f64,
    pub final_bonus: f64,
}
impl State<'_> {
    pub(super) fn owner(&self, rule: Rule) -> Option<usize> {
        self.living().find(|&i| self.job.team[i].kit == R(rule))
    }
    pub(super) fn spectacle(&self) -> Option<usize> {
        self.owner(Wish)
            .filter(|&j| self.allies[j].runtime.phase > 0)
    }
    pub(super) fn show_power(&self) -> bool {
        self.spectacle().is_some_and(|j| self.job.team[j].rank >= 2)
    }
    fn base_rating(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let a = &self.allies[i];
        let x = &u.trace[0];
        let speed = self.speed(i);
        let conversion = match u.kit {
            R(Stream | Punchline) => {
                (((self.atk(i) - x[0]).max(0.) / x[1]).floor() * x[2]).min(x[3])
            }
            R(Highscore | Fortune | Toast) if speed >= x[0] => {
                x[1] + (speed - x[0]).min(x[4]) * x[3]
            }
            R(Learning) if u.armor >= x[0] => {
                x[1] + ((u.armor - x[0]).min(x[4]) / x[2]).floor() * x[3]
            }
            R(Wish) => {
                let v = &u.trace[2];
                if speed >= v[1] {
                    v[3]
                } else if speed >= v[0] {
                    v[2]
                } else {
                    0.
                }
            }
            R(Vixen) => self.crit_damage(i) * u.params[3][4],
            _ => 0.,
        };
        let mut rating = u.elation
            + conversion
            + a.fx.get(DreamStage)
            + a.fx.get(GoodShow)
            + a.fx.get(SparkCrit);
        rating += a.fx.get(ResonantJoy);
        let mut stream: f64 = 0.;
        let mut enchant = false;
        for j in self.living() {
            let v = &self.job.team[j];
            let r = &self.allies[j].runtime;
            if v.kit == R(Wish) && r.partner == Some(i) {
                rating += v.params[1][0];
            }
            if v.kit == R(Toast) && self.cast().len() > 1 {
                rating += v.trace[1][4] + if i == j { v.trace[1][0] } else { 0. };
            }
            if v.kit == R(Fortune) && v.rank >= 2 && r.phase > 0 {
                rating += 0.16;
            }
            if v.kit == R(Learning) && v.rank >= 1 {
                rating += [0., 0., 0.1, 0.2, 0.6][self.cast().len()];
            }
            if v.card == 23053 && r.broadcast {
                stream = stream.max(v.cp[3]);
            }
            if v.four == 130 && r.show_count > 0 && !enchant {
                rating += v.suit()[4];
                enchant = true;
            }
        }
        rating
            + stream
            + match u.card {
                20023 if a.runtime.performing => u.cp[0],
                21065 => u.cp[1] * u.cp[2].min(a.runtime.show_count as f64),
                _ => 0.,
            }
    }
    pub fn elation_rating(&self, i: usize) -> f64 {
        let mut x = self.base_rating(i);
        for j in self.living() {
            let u = &self.job.team[j];
            if u.kit == R(Fortune) && self.allies[j].runtime.phase > 0 {
                x += u.params[1][1] * self.base_rating(j);
            }
        }
        x
    }
    fn scholars(&self) -> usize {
        self.job
            .team
            .iter()
            .filter(|v| v.path == star_domain::Path::Mage)
            .count()
    }
    pub(crate) fn passive_crit(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let x = &u.trace[0];
        let n = match u.kit {
            R(Punchline) => u.trace[1][0],
            R(Vixen | Syncopation | Resonance | Rainbow) => x[0],
            R(Fever) => u.trace[2][0],
            R(Wish) if self.allies[i].runtime.phase > 0 => {
                if u.rank >= 2 {
                    0.2
                } else {
                    0.12
                }
            }
            R(Wager) => (((u.armor - x[2]).max(0.) / 100.).floor() * x[0]).min(x[1]),
            R(Duel) => (self.break_bonus(i) * x[0]).min(x[1]),
            R(Deduction) => self.allies[i].runtime.points as f64 * x[0],
            _ => 0.,
        };
        let mut lucky: f64 = 0.;
        for j in self.living() {
            let v = &self.job.team[j];
            if v.card == 23054 && self.allies[j].fx.get(Lucky) > 0. {
                lucky = lucky.max(v.cp[1]);
            }
        }
        n + lucky
    }
    pub(crate) fn passive_cd(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let a = &self.allies[i];
        let f = &a.fx;
        let mut cd = f.get(ActorCd) + f.get(RhythmCd) + f.get(Prizes) + a.runtime.gate_cd;
        cd += f.get(Midsummer) + f.get(JokeGate) + f.get(Ovation);
        if u.kit == R(Highscore) {
            let t = &u.params[3];
            let cap = (1. - self.raw_crit(i)).max(0.) / t[3].max(f64::EPSILON);
            cd += (a.energy - cap).max(0.) * t[5];
            if self.spectacle().is_some() {
                cd += 0.4;
            }
        }
        let x = &u.trace[0];
        cd += match u.kit {
            R(Sublime) if self.scholars() == 1 || u.rank >= 6 => u.trace[1][0],
            R(Fortune) => u.trace[1][3],
            R(Toast) => u.trace[2][0],
            R(Duel) => (self.break_bonus(i) * x[2]).min(x[3]),
            R(Syncopation) => (((u.atk - x[1]).max(0.) / x[2]).floor() * x[3]).min(x[4]),
            R(Deduction) => a.runtime.points as f64 * x[1],
            R(Vixen) if u.rank >= 2 => 0.36,
            _ => 0.,
        };
        if u.card == 20024 && self.punch_count() as f64 >= u.cp[0] {
            cd += u.cp[1];
        }
        if u.card == 22009 {
            cd += self.cast().len() as f64 * u.cp[0]
                + if self.owner(Wish).is_some() {
                    u.cp[1]
                } else {
                    0.
                };
        }
        let mut lucky: f64 = 0.;
        for j in self.living() {
            let v = &self.job.team[j];
            let ally = &self.allies[j];
            if v.kit == R(Interpret) && self.scholars() >= v.trace[1][3] as usize {
                cd += v.trace[1][0];
            }
            if v.kit == R(Stream) {
                cd += (self.punch_count() as f64 * v.trace[2][0]).min(v.trace[2][1]);
            }
            if v.kit == R(Bait) {
                cd += v.trace[2][0];
            }
            if v.kit == R(Treasury) {
                cd += self.treasury_aura(j, i);
            }
            if v.kit == R(Wager) && v.rank >= 1 && f.find(Barrier).is_some_and(|e| e.source == j) {
                cd += 0.2;
            }
            if v.card == 23054 && ally.fx.get(Lucky) > 0. {
                lucky = lucky.max(v.cp[2]);
            }
            cd += ally.fx.get(Spotlight) + ally.fx.get(Melody);
        }
        cd + lucky
    }
    fn treasury_aura(&self, j: usize, i: usize) -> f64 {
        let x = &self.job.team[j].trace[2];
        let target = &self.job.team[i];
        x[0] + if target.special() {
            0.
        } else {
            ((self.ultimate_cost(i) - x[2]).max(0.) * x[3]).min(x[4])
        }
    }
    pub(crate) fn passive_atk(&self, i: usize) -> f64 {
        let u = &self.job.team[i];
        let mut factor = 0.;
        for j in self.living() {
            let v = &self.job.team[j];
            match v.kit {
                R(Treasury) => factor += self.treasury_aura(j, i),
                R(Gems) if matches!(u.kit, R(Gems | Circuit)) => factor += v.trace[0][1],
                _ => (),
            }
        }
        factor * u.base_atk
    }
    pub(crate) fn modifiers(&self, i: usize, k: usize, act: Action, joy: bool) -> Modifiers {
        let mut m = Modifiers::default();
        let u = &self.job.team[i];
        let a = &self.allies[i];
        let e = &self.enemies[k].fx;
        m.bonus = a.fx.get(ThunderCore) + a.fx.get(Rainfall) + a.fx.get(Ignition);
        m.ignore += a.fx.get(SummerIgnore);
        m.vuln = e.get(PearlMark) + e.get(FlowerSeason);
        match u.kit {
            R(Wish) if a.runtime.phase > 0 => m.ignore += if u.rank >= 2 { 0.6 } else { 0.3 },
            R(Vixen) => {
                if u.rank >= 1 {
                    m.pen += 0.2;
                }
                if u.rank >= 4 {
                    m.ignore += 0.15;
                }
                if self.spectacle().is_some() {
                    m.ignore += if self.show_power() { 0.24 } else { 0.1 };
                }
            }
            R(Toast) if u.rank >= 1 => m.pen += 0.24,
            R(Stream) if u.rank >= 6 => m.pen += 0.2,
            R(Fever) if a.runtime.deadline.is_some() => {
                m.bonus += u.enhanced[2] + u.enhanced[3] * a.runtime.points as f64
            }
            R(Arcana) => m.bonus += ((u.hit - 1.).max(0.) * u.trace[2][0]).min(u.trace[2][1]),
            R(Gravity) if self.enemies[k].tough <= 0. && self.monster(k).tough > 0. => {
                m.bonus += u.trace[2][0]
            }
            R(Deduction) => {
                let x = &u.trace[2];
                let n = e.items.iter().filter(|fx| fx.key != Rime).count() as f64;
                if n >= x[0] {
                    m.bonus += (n * x[1]).min(x[2]);
                }
            }
            R(Bait) if act == Follow => {
                m.bonus += u.trace[1][0] + u.trace[1][2] * a.runtime.points as f64
            }
            R(Duel) if u.rank >= 1 => m.ignore += 0.16,
            _ => (),
        }
        if let Some(mark) = e.find(FurnaceMark) {
            m.cd += mark.value;
            if mark.source == i && u.card == 23059 {
                m.cd += u.cp[4];
            }
        }
        if u.four == 132 && e.get(Weak) > 0. {
            m.cd += u.suit()[0];
        }
        if u.card == 23024 && e.get(Mirage) > 0. {
            m.bonus += u.cp[1] + if act == Ult { u.cp[2] } else { 0. };
        }
        if u.card == 23062 && act == Ult {
            m.bonus += (u.cp[2] * self.ultimate_cost(i)).min(u.cp[5]);
        }
        if joy {
            if u.four == 129 {
                let x = u.suit();
                m.ignore += x[0]
                    + ((a.runtime.accumulated_punch as f64 / x[1])
                        .floor()
                        .min(x[3]))
                        * x[2];
            }
            m.ignore += match u.card {
                23053 => u.cp[5] * a.runtime.paid_total as f64,
                23057 => u.cp[1],
                21066 if a.runtime.performing => u.cp[1],
                _ => 0.,
            };
            m.vuln += e.get(Mushroom);
        } else if u.kit == R(Crimson) {
            let count = self
                .job
                .team
                .iter()
                .filter(|v| v.path == star_domain::Path::Warlock)
                .count()
                .saturating_sub(1)
                + usize::from(u.rank >= 2);
            if count > 0 {
                m.final_bonus = u.trace[1][count.min(2) - 1] - 1.;
            }
            if act == Ult {
                m.pen += u.params[3][1];
            }
        }
        let mut blessing: f64 = 0.;
        for j in self.living() {
            let v = &self.job.team[j];
            let r = &self.allies[j].runtime;
            if v.card == 23065 && r.blessing {
                blessing = blessing.max(v.cp[3]);
            }
            if v.four == 127 && r.hero {
                m.bonus += v.suit()[1];
            }
            match v.kit {
                R(Sublime) if self.scholars() >= 2 || v.rank >= 6 => m.bonus += v.trace[1][1],
                R(Bow) if u.element == Element::Imaginary => m.bonus += v.trace[1][0],
                R(Recollection) => {
                    let x = &v.trace[2];
                    m.bonus += v.params[3][1];
                    let excess = self.speed(j) - x[0];
                    if excess >= 0. {
                        m.bonus += x[3];
                        if i == j && u.element == Element::Ice {
                            m.pen += excess.floor().min(x[2]) * x[1];
                        }
                    }
                }
                R(Bait) if act == Follow => m.cd += v.trace[2][1],
                R(Gems) if matches!(u.kit, R(Gems | Circuit)) => m.pen += v.trace[0][2],
                R(Treasury) if v.rank >= 6 => m.pen += 0.2,
                R(Learning) if v.rank >= 6 && r.charges > 0 => m.pen += 0.2,
                R(Fever) => {
                    if r.charges > 0 {
                        m.vuln += v.enhanced[3 + r.charges.min(3)];
                    }
                    if r.deadline.is_some() {
                        m.ignore += v.params[3][7] + v.params[3][8] * r.points as f64;
                    }
                    if v.rank >= 2 {
                        m.pen += 0.18;
                    }
                }
                R(Wrath) => {
                    if r.deadline.is_some() {
                        let x = &v.trace[2];
                        m.bonus += x[0];
                        let other = self
                            .job
                            .team
                            .iter()
                            .enumerate()
                            .any(|(l, t)| l != j && t.path == star_domain::Path::Warlock);
                        if other && act == Ult {
                            m.bonus += x[1];
                        } else if !other && i == j {
                            m.bonus += x[2];
                        }
                        if v.rank >= 1 {
                            m.pen += 0.2;
                        }
                        if v.rank >= 4 {
                            m.bonus += 0.5;
                        }
                    }
                    if v.rank >= 2 && matches!(act, Ult | Follow) {
                        m.bonus += 0.75;
                    }
                }
                R(Stream) => {
                    if v.rank >= 1 {
                        m.pen += 0.015 * self.punch_count().min(10) as f64;
                    }
                    if self.spectacle().is_some() {
                        m.ignore += if self.show_power() { 0.2 } else { 0.15 };
                    }
                }
                R(Highscore) if r.phase > 0 && v.rank >= 1 => m.vuln += 0.2,
                R(Fortune) if joy && v.rank >= 1 => m.ignore += 0.2,
                _ => (),
            }
        }
        m.ignore += blessing;
        m
    }
}
