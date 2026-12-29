//! Incarnation and lance share a health pool. The controller is not a sixth
//! target. The skill rotation is an approximation, not an encounter script.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrifeEvent {
    Armor,
    Exposed,
    Titan,
    Glory,
    Conquer(usize),
    Liberate(usize),
    Absorb(usize),
    Lance,
    Plating(usize),
    Unguarded(usize),
    Reinforce(usize),
    Consume(usize),
    Feast(usize),
    Release(usize),
    Rehearsal,
    Interrupted,
    Dazzled(usize),
    Archers(usize),
    ArcherLoss,
    Swarm(usize),
    Explosion(usize),
    Collapse,
    Regenerate,
    Rival(usize),
    Erosion(usize),
    Wind(usize),
    Split(usize),
    Eclipse,
}
#[derive(Clone, Debug)]
pub struct Strife {
    pub layers: u8,
    pub titan: bool,
    pub glory: [u8; 4],
    pub lance_at: f64,
    pub protected: bool,
    turns: usize,
    absorb_next: bool,
    suppression: [f64; 4],
}
impl Strife {
    pub(crate) fn new(at: f64) -> Self {
        Self {
            layers: 7,
            titan: false,
            glory: [0; 4],
            lance_at: at,
            protected: false,
            turns: 0,
            absorb_next: false,
            suppression: [0.; 4],
        }
    }
}
impl Wave {
    pub(crate) fn combatant(&self, index: usize) -> &Monster {
        if index == self.group.len() {
            self.conquest
                .as_deref()
                .or(self.reinforcement.as_deref())
                .expect("compiled summon template")
        } else {
            &self.group[index]
        }
    }
}
impl State<'_> {
    pub fn recovery_cap(&self, i: usize) -> f64 {
        let hp = self.max_hp(i);
        let mut loss = self.strife.as_ref().map_or(0., |r| r.suppression[i]);
        for (k, e) in self.enemies.iter().enumerate().filter(|(_, e)| e.hp > 0.) {
            if e.captive == Some(i) {
                loss += 0.5 * e.hp / self.monster(k).bars[0];
            }
            if let Some(f) = e.feast.filter(|f| f.target == i) {
                loss += f64::from(f.stacks) / 12.;
            }
        }
        hp * (1. - loss.min(0.95))
    }
    pub(crate) fn glory_action(&mut self, c: Choice) {
        if let Some(r) = &mut self.strife {
            if r.titan && matches!(c.action, Action::Skill | Action::Ult) {
                r.glory[c.actor] = (r.glory[c.actor] + 1).min(2);
            }
        }
    }
    pub(crate) fn toughness_locked(&self, k: usize) -> bool {
        self.strife
            .as_ref()
            .is_some_and(|r| r.protected && self.enemies[k].captive.is_none())
    }
    // Environmental losses cannot crit, charge a kill or inflate player damage.
    pub(crate) fn recoil_loss(&mut self, k: usize, ratio: f64, kind: StrifeEvent) {
        let maximum = self.monster(k).bars[self.enemies[k].phase];
        self.collateral_loss(k, maximum * ratio, kind);
    }
    pub(crate) fn collateral_loss(&mut self, k: usize, amount: f64, kind: StrifeEvent) {
        let hit = self.enemy_loss(k, amount);
        if hit <= 0. {
            return;
        }
        if self.enemies[k].index == self.job.waves[self.wave].group.len() {
            self.summon_recoil += hit;
        } else {
            self.recoil += hit;
        }
        self.note(Motion::Strife(kind), hit);
    }
    pub(crate) fn restore_fraction(&mut self, i: usize, fraction: f64) {
        let u = &self.job.team[i];
        if !u.special() && self.allies[i].hp > 0. {
            let old = self.allies[i].energy;
            self.allies[i].energy = (old + fraction * self.ultimate_cost(i)).min(u.cap);
            self.energy_event(i, old);
        }
    }
    // Called once for a completed attack, regardless of segments and targets.
    pub(crate) fn armor_attack(&mut self, i: usize, mask: u8) {
        self.hostile_credit(i, mask);
        let Some(r) = &mut self.strife else { return };
        let Some(k) = self
            .enemies
            .iter()
            .position(|e| e.captive.is_none() && e.hp > 0.)
        else {
            return;
        };
        if mask & (1 << k) == 0 {
            return;
        }
        if r.layers == 0 {
            self.recoil_loss(k, 0.01, StrifeEvent::Exposed);
            return;
        }
        let titan = r.titan;
        let cost = if titan { r.glory[i].max(1) } else { 1 };
        r.layers = r.layers.saturating_sub(cost);
        if r.layers > 0 {
            return;
        }
        self.enemies[k].dist += GAUGE * if titan { 0.3 } else { 0.1 };
        self.recoil_loss(
            k,
            0.1,
            if titan {
                StrifeEvent::Titan
            } else {
                StrifeEvent::Armor
            },
        );
        if titan {
            for j in 0..self.allies.len() {
                self.restore_fraction(j, 0.15);
            }
        } else {
            self.restore_fraction(i, 0.15);
        }
    }
    pub(crate) fn conquest_deaths(&mut self) {
        if self.strife.is_none() {
            return;
        }
        let Some(k) = self.enemies.iter().position(|e| e.captive.is_none()) else {
            return;
        };
        for index in 0..self.enemies.len() {
            let e = &self.enemies[index];
            if e.hp <= 0. {
                if let Some(i) = e.captive {
                    self.recoil_loss(k, 0.135, StrifeEvent::Liberate(i));
                }
            }
        }
    }
    fn summon_conquest(&mut self) {
        if self.enemies.len() != 1 {
            return;
        }
        let living = self.living().collect::<Vec<_>>();
        for &i in &living {
            self.spawn(1, Some(i));
            self.allies[i].hp = self.allies[i].hp.min(self.recovery_cap(i));
        }
        self.enemies[..=living.len() / 2].rotate_left(1);
        self.note(Motion::Strife(StrifeEvent::Conquer(living.len())), 0.);
    }
    fn dismiss_conquest(&mut self) {
        for k in 0..self.enemies.len() {
            if self.enemies[k].captive.is_some() {
                self.clear_effects(Subject::Enemy(k), Change::Depart);
            }
        }
        self.enemies.retain(|e| e.captive.is_none());
    }
    pub(crate) fn transition_strife(&mut self) {
        self.dismiss_conquest();
        if self.enemies.is_empty() {
            self.strife = None;
            return;
        }
        // Phase changes clear the previous adds, not the independent lance clock.
        let prev = self.strife.as_ref().unwrap();
        let mut r = Strife::new(prev.lance_at);
        r.suppression = prev.suppression;
        self.strife = Some(r);
    }
    // The lance has its own clock. Breaking/delaying the body does not pull it.
    pub(crate) fn lance_turn(&mut self) {
        let k = self
            .enemies
            .iter()
            .position(|e| e.captive.is_none())
            .unwrap();
        let second = self.enemies[k].phase == 1;
        let next = self.av + 2. * GAUGE / self.monster(k).speed;
        self.reset_credit();
        self.crossings = 0;
        let mut loss = [0.; 4];
        for (j, e) in self.enemies.iter().enumerate() {
            if let Some(i) = e.captive {
                loss[i] = 0.15 * e.hp / self.monster(j).bars[0];
            }
        }
        let count = self.enemies.len() - 1;
        self.dismiss_conquest();
        let r = self.strife.as_mut().unwrap();
        for (cap, n) in r.suppression.iter_mut().zip(loss) {
            *cap = (*cap + n).min(0.95);
        }
        r.lance_at = next;
        if r.absorb_next {
            r.absorb_next = false;
            r.protected = true;
            self.enemies[0].tough = self.monster(0).tough;
            self.remove(Subject::Enemy(0), Fx::Frozen, Change::Remove);
            self.note(Motion::Strife(StrifeEvent::Absorb(count)), 0.);
            self.transfer_crimson();
            self.note(Motion::Strife(StrifeEvent::Lance), 0.);
            self.hostile_all(0, 0.9, 10., true);
            self.strife.as_mut().unwrap().protected = false;
        } else {
            r.absorb_next = second;
            self.summon_conquest();
        }
        if self.living().next().is_none() {
            self.end = End::Loss;
        } else {
            self.settle();
        }
    }
    pub(crate) fn strife_turn(&mut self, k: usize) -> bool {
        let second = self.enemies[k].phase == 1;
        let r = self.strife.as_mut().unwrap();
        let step = r.turns % if second { 3 } else { 2 };
        r.turns += 1;
        r.glory = [0; 4];
        if r.titan && r.layers > 0 {
            r.layers = 7;
        }
        r.titan = false;
        self.enemies[k].dist = GAUGE;
        match step {
            0 => {
                if let Some(i) = self.hostile_target() {
                    self.hostile_hits(k, &[(i, if second { 2.8 } else { 2.6 })], 15., false);
                }
                if self.enemies[k].tough > 0. {
                    self.hostile_all(k, if second { 1.8 } else { 1.6 }, 10., false);
                }
            }
            1 => {
                let hits = (0..5)
                    .filter_map(|_| self.hostile_target().map(|i| (i, 0.9)))
                    .collect::<Vec<_>>();
                self.hostile_hits(k, &hits, 5., false);
                if self.enemies[k].hp > 0.
                    && self.enemies[k].tough > 0.
                    && self.living().next().is_some()
                {
                    self.hostile_all(k, 0.8, 5., false);
                    let r = self.strife.as_mut().unwrap();
                    r.titan = true;
                    r.layers = 12;
                    r.glory = [1; 4];
                    self.note(Motion::Strife(StrifeEvent::Glory), 0.);
                }
            }
            _ => {
                self.hostile_all(k, 14. / self.living().count().max(1) as f64, 15., false);
                if self.enemies[k].hp > 0. && self.enemies[k].tough > 0. {
                    if let Some(i) = self.hostile_target() {
                        let hits = self
                            .living()
                            .filter(|&j| i.abs_diff(j) <= 1)
                            .map(|j| (j, if i == j { 1.6 } else { 1.4 }))
                            .collect::<Vec<_>>();
                        self.hostile_hits(k, &hits, 10., false);
                    }
                }
            }
        }
        let r = self.strife.as_mut().unwrap();
        if !r.titan {
            r.layers = 7;
        }
        true
    }
}
