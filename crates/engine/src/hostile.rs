//! Optional maze scripts compiled from the encounter, never selected by the solver.
use super::*;
use EnemyScript::*;
use Subject::{Ally, Enemy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyScript {
    Basic,
    Fighter,
    Vanguard,
    Devourer,
    Rocker,
    Griffin,
    Archer,
    Swarm,
    Larva,
}
impl EnemyScript {
    pub fn summons(self) -> Option<Self> {
        match self {
            Vanguard => Some(Fighter),
            Griffin => Some(Archer),
            Swarm => Some(Larva),
            _ => None,
        }
    }
    pub fn layers(self) -> u8 {
        match self {
            Fighter => 3,
            Vanguard => 6,
            _ => 0,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Feast {
    pub target: usize,
    pub stacks: u8,
    stored: f64,
}
impl Feast {
    pub fn attack(self) -> f64 {
        self.stored * f64::from(self.stacks) / 6.
    }
}
impl State<'_> {
    pub(crate) fn stolen_attack(&self, i: usize) -> f64 {
        self.enemies
            .iter()
            .filter(|e| e.hp > 0.)
            .filter_map(|e| e.feast)
            .filter(|f| f.target == i)
            .map(Feast::attack)
            .sum()
    }
    pub(crate) fn direct_factor(&self, i: usize, k: usize) -> f64 {
        self.plating_factor(k)
            * if self.enemies[k].captive == Some(i) {
                2.2
            } else {
                1.
            }
    }
    pub(crate) fn plating_factor(&self, k: usize) -> f64 {
        let e = &self.enemies[k];
        if let Some(r) = &self.strife {
            if e.captive.is_none() && r.layers > 0 {
                return if r.titan { 0.7 } else { 0.9 };
            }
        }
        if e.plating == 0 {
            return 1.;
        }
        match self.monster(k).script {
            Vanguard => 0.8,
            Fighter => 0.7,
            _ => 1.,
        }
    }
    pub(crate) fn hostile_credit(&mut self, i: usize, mask: u8) {
        for k in 0..self.enemies.len() {
            if mask & (1 << k) == 0 {
                continue;
            }
            let e = &mut self.enemies[k];
            if let Some(f) = &mut e.feast {
                f.stacks -= 1;
                if f.stacks == 0 || e.tough == 0. || e.hp <= 0. {
                    let bonus = f.stored * 0.5;
                    e.feast = None;
                    if self.allies[i].hp > 0. {
                        self.apply(Ally(i), Fx::ReturnedAtk, bonus, 3., i, Cause::Field);
                        self.note(Motion::Strife(StrifeEvent::Release(i)), 0.);
                    }
                }
                continue;
            }
            if e.hp <= 0. {
                continue;
            }
            let serial = e.serial;
            let (burst, open, energy) = match self.monster(k).script {
                Vanguard => (0.15, 0.03, 0.15),
                Fighter => (0.1, 0.06, 0.3),
                _ => continue,
            };
            let e = &mut self.enemies[k];
            if e.plating == 0 {
                self.recoil_loss(k, open, StrifeEvent::Unguarded(serial));
            } else {
                e.plating -= 1;
                if e.plating == 0 {
                    e.dist += GAUGE * 0.1;
                    self.recoil_loss(k, burst, StrifeEvent::Plating(serial));
                    self.restore_fraction(i, energy);
                }
            }
        }
    }
    pub(crate) fn dismiss_orphans(&mut self) {
        for k in (0..self.enemies.len()).rev() {
            if self.enemies[k]
                .owner_serial
                .is_some_and(|n| !self.enemies.iter().any(|e| e.serial == n))
            {
                self.clear_effects(Enemy(k), Change::Depart);
                self.enemies.remove(k);
            }
        }
    }
    pub(crate) fn hostile_target(&mut self) -> Option<usize> {
        let mut roll = self.random() * search::sum(self.living().map(|j| self.threat(j)));
        let mut picked = None;
        for j in self.living() {
            picked = Some(j);
            roll -= self.threat(j);
            if roll <= 0. {
                break;
            }
        }
        picked
    }
    // A bounce can hit the same person repeatedly. Each hit can grant energy,
    // but each recipient appears only once in the attack's reaction window.
    pub(crate) fn hostile_hits(
        &mut self,
        k: usize,
        packets: &[(usize, f64)],
        energy: f64,
        percent: bool,
    ) {
        if self.enemies[k].hp <= 0. || packets.is_empty() {
            return;
        }
        let m = self.monster(k);
        let mut hits: Vec<(usize, bool, f64)> = Vec::with_capacity(4);
        for &(i, factor) in packets {
            if self.allies[i].hp <= 0. {
                continue;
            }
            let guarded = self.allies[i].fx.get(Fx::Barrier) > 0.;
            let amount = if percent {
                self.max_hp(i) * factor
            } else {
                let stolen = self.enemies[k].feast.map_or(0., Feast::attack);
                self.incoming(m, i)
                    * factor
                    * (1. + stolen / m.attack.max(1.))
                    * (1. - self.enemies[k].fx.get(Fx::Endurance))
            };
            let hit = self.receive(i, amount);
            self.note(Motion::Enemy(self.enemies[k].serial, i), hit);
            if self.allies[i].hp > 0. && matches!(m.script, Griffin | Archer) {
                self.erode(i, 0.5 * hit);
                if m.script == Griffin && self.enemies[k].invasion.charging {
                    let amount = std::mem::take(&mut self.allies[i].erosion);
                    if amount > 0. {
                        let lost = self.unshielded_loss(i, amount);
                        self.note(Motion::Strife(StrifeEvent::Erosion(i)), lost);
                    }
                }
            }
            if self.allies[i].hp > 0. {
                self.gain(i, energy);
                if let Some(h) = hits.iter_mut().find(|h| h.0 == i) {
                    h.2 += hit;
                } else {
                    hits.push((i, guarded, hit));
                }
            } else {
                self.expanded_depart(i);
            }
        }
        hits.retain(|h| self.allies[h.0].hp > 0.);
        for &(i, _, _) in &hits {
            self.react(i, false);
        }
        self.counter_group(k, &hits);
        self.drain_rescue();
        self.rescue();
    }
    pub(crate) fn hostile_all(&mut self, k: usize, factor: f64, energy: f64, percent: bool) {
        let packets = self.living().map(|i| (i, factor)).collect::<Vec<_>>();
        self.hostile_hits(k, &packets, energy, percent);
    }
    pub(crate) fn scripted_turn(&mut self, k: usize) -> bool {
        let kind = self.monster(k).script;
        if kind == Basic {
            return false;
        }
        let turn = self.enemies[k].moves;
        self.enemies[k].moves += 1;
        self.enemies[k].dist = GAUGE;
        let serial = self.enemies[k].serial;
        match kind {
            Vanguard if turn % 3 == 2 => {
                let mut count = 0;
                // Summons are appended, never inserted before their owner.
                for j in (k + 1..self.enemies.len()).rev() {
                    if self.enemies[j].owner_serial == Some(serial) {
                        self.clear_effects(Enemy(j), Change::Depart);
                        self.enemies.remove(j);
                        count += 1;
                    }
                }
                if count > 0 {
                    self.note(Motion::Strife(StrifeEvent::Consume(count)), 0.);
                    self.transfer_crimson();
                }
                let size = self.living().count().max(1) as f64;
                self.hostile_all(k, (12. + 4. * count as f64) / size, 20., false);
                for i in self.living().collect::<Vec<_>>() {
                    if self.random() < 1. - self.job.team[i].resistance {
                        self.apply(Ally(i), Fx::SweepVuln, 1.2 / size, 2., i, Cause::Field);
                    }
                }
            }
            Vanguard => {
                let mut targets = self.living().map(|i| (i, 2.8)).collect::<Vec<_>>();
                if turn % 3 == 1 {
                    targets.reverse();
                }
                targets.truncate(3);
                self.hostile_hits(k, &targets, 10., false);
                if turn.is_multiple_of(3)
                    && self.enemies[k].hp > 0.
                    && self.living().next().is_some()
                {
                    let n = 2.min(5 - self.enemies.len());
                    for _ in 0..n {
                        self.spawn(self.job.waves[self.wave].group.len(), None);
                        self.enemies.last_mut().unwrap().owner_serial = Some(serial);
                    }
                    if n > 0 {
                        self.note(Motion::Strife(StrifeEvent::Reinforce(n)), 0.);
                    }
                }
            }
            Fighter => {
                if let Some(i) = self.hostile_target() {
                    self.hostile_hits(k, &[(i, 3.)], 15., false);
                }
            }
            Devourer => {
                let hungry = self.enemies[k].feast.is_none();
                if let Some(i) = self.hostile_target() {
                    self.hostile_hits(k, &[(i, 2.)], 10., false);
                    if self.allies[i].hp > 0.
                        && self.random() < 0.8 * (1. - self.job.team[i].resistance)
                    {
                        self.apply(Ally(i), Fx::FeastDef, 0.2, 1., i, Cause::Field);
                    }
                }
                if self.enemies[k].hp > 0. && self.enemies[k].tough > 0. {
                    if !hungry {
                        self.hostile_all(k, 2.4, 5., false);
                    } else if let Some(i) = self.hostile_target() {
                        self.enemies[k].feast = Some(Feast {
                            target: i,
                            stacks: 6,
                            stored: self.job.team[i].base_atk.min(1000.),
                        });
                        self.allies[i].hp = self.allies[i].hp.min(self.recovery_cap(i));
                        self.note(Motion::Strife(StrifeEvent::Feast(i)), 0.);
                    }
                }
            }
            Rocker | Griffin | Archer | Swarm | Larva => self.invasion_turn(k, kind, turn),
            Basic => unreachable!(),
        }
        self.enemies[k].plating = kind.layers();
        true
    }
}
