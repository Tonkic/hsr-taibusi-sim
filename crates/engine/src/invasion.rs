//! Optional maze encounters. Rotation, status durations and collateral coefficients
//! are approximations. Summons have an owner serial, never a fixed field slot.
use super::*;
use EnemyScript::*;
use StrifeEvent as Event;

impl State<'_> {
    pub fn choosing_rival(&self) -> bool {
        self.job.model == 4
            && self
                .enemies
                .iter()
                .any(|e| e.hp > 0. && e.invasion.choosing)
    }
    pub(crate) fn choose_rival(&mut self, i: usize) {
        let Some(e) = self
            .enemies
            .iter_mut()
            .find(|e| e.hp > 0. && e.invasion.choosing)
        else {
            return;
        };
        e.invasion.choosing = false;
        e.invasion.rival = Some(i);
        self.allies[i].dist = 0.;
        if let Some(at) = self.allies[i].runtime.clock.as_mut() {
            *at = self.av;
        }
        self.note(Motion::Strife(Event::Rival(i)), 0.);
    }
    pub fn enemy_speed(&self, k: usize) -> f64 {
        let e = &self.enemies[k];
        let a = &e.invasion;
        let speed = self.monster(k).speed;
        if self.monster(k).script == Archer && e.owner_serial.is_some() {
            return 0.;
        }
        let extra = if a.haste > 0 {
            if self.monster(k).script == Larva {
                20.
            } else {
                50.
            }
        } else {
            0.
        };
        speed * (1. - e.fx.get(Fx::Slow) + if a.rival.is_some() { 0.5 } else { 0. }) + extra
    }
    pub fn invasion_vulnerability(&self, k: usize) -> f64 {
        let a = &self.enemies[k].invasion;
        f64::from(a.deaths) * 0.1
            + if a.collapsed { 0.5 } else { 0. }
            + if a.exposed > 0 { 0.4 } else { 0. }
    }
    pub(crate) fn can_crit_target(&self, i: usize, k: usize) -> bool {
        if self.monster(k).script != Larva {
            return true;
        }
        self.enemies
            .iter()
            .find(|e| Some(e.serial) == self.enemies[k].owner_serial && e.hp > 0.)
            .and_then(|e| e.invasion.rival)
            .is_none_or(|r| r == i)
    }
    pub(crate) fn interrupt_rehearsal(&mut self) {
        for k in 0..self.enemies.len() {
            if self.monster(k).script != Rocker || self.enemies[k].hp <= 0. {
                continue;
            }
            let e = &mut self.enemies[k];
            e.invasion.excited = true;
            if std::mem::take(&mut e.invasion.rehearsal) {
                e.moves = 2;
                e.invasion.exposed = 2;
                self.add_jokes(10);
                self.note(Motion::Strife(Event::Interrupted), 0.);
            }
        }
    }
    fn children(&self, k: usize) -> Vec<usize> {
        let serial = self.enemies[k].serial;
        self.enemies
            .iter()
            .enumerate()
            .filter_map(|(j, e)| (e.owner_serial == Some(serial) && e.hp > 0.).then_some(j))
            .collect()
    }
    fn reinforce(&mut self, k: usize, limit: usize) -> usize {
        if self.enemies[k].hp <= 0. || self.living().next().is_none() {
            return 0;
        }
        let n = limit.min(5 - self.enemies.len());
        let owner = self.enemies[k].serial;
        for _ in 0..n {
            self.spawn(self.job.waves[self.wave].group.len(), None);
            self.enemies.last_mut().unwrap().owner_serial = Some(owner);
        }
        n
    }
    // An explosion can kill an earlier slot. Resolve to a fixed point before
    // compacting the vector, then collapse each nest only once.
    pub(crate) fn invasion_deaths(&mut self) {
        let Some(add) = self.job.waves[self.wave].reinforcement.as_deref() else {
            return;
        };
        if !matches!(add.script, Archer | Larva) {
            return;
        }
        let mut done = 0u8;
        while let Some(j) = self
            .enemies
            .iter()
            .enumerate()
            .position(|(j, e)| e.owner_serial.is_some() && e.hp <= 0. && done & (1 << j) == 0)
        {
            done |= 1 << j;
            let Some(k) = self
                .enemies
                .iter()
                .position(|e| Some(e.serial) == self.enemies[j].owner_serial)
            else {
                continue;
            };
            if add.script == Archer {
                self.recoil_loss(k, 0.12, Event::ArcherLoss);
            } else {
                let a = &mut self.enemies[k].invasion;
                a.deaths = (a.deaths + 1).min(10);
                for t in 0..self.enemies.len() {
                    self.collateral_loss(
                        t,
                        add.bars[0] * 0.15,
                        Event::Explosion(self.enemies[j].serial),
                    );
                }
            }
        }
        if done == 0 || add.script != Larva {
            return;
        }
        for k in 0..self.enemies.len() {
            if self.monster(k).script != Swarm
                || self.enemies[k].hp <= 0.
                || !self.children(k).is_empty()
            {
                continue;
            }
            let e = &mut self.enemies[k];
            let a = &mut e.invasion;
            if a.rival.is_none() && !a.choosing {
                continue;
            }
            a.rival = None;
            a.choosing = false;
            a.collapsed = true;
            a.instinct = 0;
            a.regen = 0.;
            e.dist += GAUGE * 2.;
            e.tough = 0.;
            self.note(Motion::Strife(Event::Collapse), 0.);
        }
    }
    fn rocker_turn(&mut self, k: usize, turn: usize) {
        let step = turn % 3;
        if step == 1 {
            self.enemies[k].invasion.rehearsal = false;
            self.hostile_all(k, 5., 20., false);
            return;
        }
        let mut targets = self.living().map(|i| (i, 2.8)).collect::<Vec<_>>();
        if step == 0 {
            let first = targets.len().saturating_sub(3);
            targets.drain(..first);
        } else {
            targets.truncate(3);
        }
        self.hostile_hits(k, &targets, 10., false);
        if self.enemies[k].hp <= 0. || self.enemies[k].tough <= 0. {
            return;
        }
        if step == 0 {
            self.enemies[k].invasion.rehearsal = true;
            self.note(Motion::Strife(Event::Rehearsal), 0.);
        } else {
            let party = std::mem::take(&mut self.enemies[k].invasion.excited);
            for j in 0..self.enemies.len() {
                if j == k || self.enemies[j].hp <= 0. {
                    continue;
                }
                if party {
                    self.enemies[j].invasion.sleep = 2;
                    self.recoil_loss(j, 0.1, Event::Dazzled(self.enemies[j].serial));
                } else {
                    self.enemies[j].invasion.haste = 1;
                }
            }
            if party {
                self.add_jokes(10);
            }
        }
    }
    fn griffin_turn(&mut self, k: usize, turn: usize) {
        let boosted = self.enemies[k].invasion.charging;
        self.hostile_all(k, if boosted { 4.5 } else { 3. }, 10., false);
        self.enemies[k].invasion.charging = false;
        for j in self.children(k) {
            if self.enemies[k].hp <= 0. {
                return;
            }
            if self.enemies[j].invasion.sleep > 0 {
                self.enemies[j].invasion.sleep -= 1;
                continue;
            }
            if self.enemies[j].tough <= 0. || self.enemies[j].fx.get(Fx::Frozen) > 0. {
                self.enemies[j].tough = self.monster(j).tough;
                self.enemies[j].fx.items.retain(|v| v.key != Fx::Frozen);
                self.note(Motion::Recover(self.enemies[j].serial), 0.);
            } else {
                self.hostile_all(j, 2.5, 10., false);
            }
        }
        if self.enemies[k].tough <= 0. || self.enemies[k].hp <= 0. {
            return;
        }
        if turn.is_multiple_of(3) {
            let n = self.reinforce(k, 2);
            if n > 0 {
                self.note(Motion::Strife(Event::Archers(n)), 0.);
            }
        } else if turn % 3 == 1 {
            self.enemies[k].invasion.charging = true;
            self.note(Motion::Strife(Event::Eclipse), 0.);
        }
    }
    fn swarm_turn(&mut self, k: usize, turn: usize) {
        let bugs = self.children(k);
        let n = bugs.len() as f64;
        let mark = self.enemies[k].invasion.rival;
        if self.enemies[k].invasion.instinct >= 5 {
            self.enemies[k].moves = turn;
            self.enemies[k].invasion.instinct = 0;
            self.hostile_all(k, 3. + n * 0.5, 10., false);
            let maximum = self.monster(k).bars[self.enemies[k].phase];
            let e = &mut self.enemies[k];
            if e.hp > 0. {
                let heal = std::mem::take(&mut e.invasion.regen)
                    .min((maximum - e.elation_debt - e.hp).max(0.));
                e.hp += heal;
                self.enemy_heal += heal;
                self.note(Motion::Strife(Event::Regenerate), heal);
            }
            return;
        }
        let hunger = mark.is_some() && turn % 2 == 1;
        if let Some(i) = self.hostile_target() {
            self.hostile_hits(
                k,
                &[(i, if hunger { 3. + n * 0.4 } else { 2.4 + n * 0.3 })],
                10.,
                false,
            );
        }
        if self.enemies[k].hp <= 0. || self.enemies[k].tough <= 0. || self.living().next().is_none()
        {
            return;
        }
        if mark.is_none() {
            let count = self.reinforce(k, 4);
            if count > 0 {
                let e = &mut self.enemies[k];
                e.moves = 1;
                e.invasion.choosing = true;
                e.invasion.instinct = 1;
                self.note(Motion::Strife(Event::Swarm(count)), 0.);
            }
        } else if hunger {
            for j in bugs {
                self.enemies[j].invasion.haste = 2;
            }
        } else if let Some(i) = self.hostile_target() {
            let packets = self
                .living()
                .filter(|j| j.abs_diff(i) <= 1)
                .map(|j| (j, if i == j { 2.4 + n * 0.3 } else { 1.8 + n * 0.3 }))
                .collect::<Vec<_>>();
            self.hostile_hits(k, &packets, 10., false);
        }
    }
    fn larva_turn(&mut self, k: usize) {
        let Some(owner) = self
            .enemies
            .iter()
            .position(|e| Some(e.serial) == self.enemies[k].owner_serial && e.hp > 0.)
        else {
            return;
        };
        // Approximate AI: prefer splitting into an open slot. Both halves
        // retain the boss as owner. Never duplicate the parent's serial.
        if self.enemies[k].invasion.split_cd == 0
            && self.enemies.len() < 5
            && self.reinforce(owner, 1) == 1
        {
            self.enemies[k].invasion.split_cd = 2;
            self.enemies.last_mut().unwrap().invasion.split_cd = 2;
            self.note(Motion::Strife(Event::Split(self.enemies[k].serial)), 0.);
            return;
        }
        self.enemies[k].invasion.split_cd = self.enemies[k].invasion.split_cd.saturating_sub(1);
        let rival = self.enemies[owner].invasion.rival;
        if let Some(i) = rival
            .filter(|&i| self.allies[i].hp > 0.)
            .or_else(|| self.hostile_target())
        {
            self.hostile_hits(k, &[(i, 2.)], 10., false);
            if self.allies[i].hp > 0. && self.random() < 1. - self.job.team[i].resistance {
                let a = &mut self.allies[i];
                a.wind_source = self.enemies[k].serial;
                a.wind_stacks = (a.wind_stacks + 1).min(5);
                a.wind_turns = 3;
            }
            let e = &mut self.enemies[owner];
            if e.hp > 0. && e.invasion.instinct < 5 {
                e.invasion.instinct += 1;
                if e.invasion.instinct == 5 {
                    e.dist = 0.;
                }
            }
        }
    }
    pub(crate) fn wind_tick(&mut self, i: usize) {
        let a = &self.allies[i];
        if a.wind_turns == 0 {
            return;
        }
        let raw = self.incoming(self.historical(a.wind_source), i) * 0.5 * f64::from(a.wind_stacks);
        self.allies[i].wind_turns -= 1;
        if self.allies[i].wind_turns == 0 {
            self.allies[i].wind_stacks = 0;
        }
        let hit = self.receive(i, raw);
        self.note(Motion::Strife(Event::Wind(i)), hit);
        if self.allies[i].hp <= 0. {
            self.expanded_depart(i);
        }
    }
    pub(crate) fn erode(&mut self, i: usize, amount: f64) {
        let missing = (self.max_hp(i) - self.allies[i].hp).max(0.);
        self.allies[i].erosion = (self.allies[i].erosion + amount).min(missing);
    }
    pub(crate) fn repair_erosion(&mut self, i: usize, amount: f64) {
        let a = &mut self.allies[i];
        if a.erosion > 0. {
            a.erosion = (a.erosion - amount).max(0.);
            if a.erosion == 0. {
                a.renewed = true;
            }
        }
    }
    pub(crate) fn erosion_attack(&mut self, i: usize, mask: u8) {
        let a = &mut self.allies[i];
        if mask == 0 || a.hp <= 0. {
            return;
        }
        a.renewed = false;
        let restore = a.erosion * (0.2 * f64::from(mask.count_ones())).min(1.);
        if restore > 0. {
            let amount = restore.min((self.recovery_cap(i) - self.allies[i].hp).max(0.));
            self.allies[i].hp += amount;
            self.repair_erosion(i, amount);
            self.note(Motion::Heal(i), amount);
        }
    }
    pub(crate) fn invasion_turn(&mut self, k: usize, kind: EnemyScript, turn: usize) {
        match kind {
            Rocker => self.rocker_turn(k, turn),
            Griffin => self.griffin_turn(k, turn),
            Archer => self.hostile_all(k, 2.5, 10., false),
            Swarm => self.swarm_turn(k, turn),
            Larva => self.larva_turn(k),
            _ => unreachable!(),
        }
    }
}
