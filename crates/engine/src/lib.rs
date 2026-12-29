//! Deterministic tactical runtime. All numerical inputs come from a compiled job.
//! No file, wire format or process dependencies. Player lines never include auto events.
mod effects;
mod expanded;
mod rules;
pub use rules::{Rule, Runtime};
mod loadout;
mod resources;
mod search;
mod skills;
mod solver;
pub use solver::{quality, SearchError, Solution};
mod hostile;
mod invasion;
mod state;
mod strife;
pub use hostile::{EnemyScript, Feast};
pub use strife::{Strife, StrifeEvent};
mod triggers;
pub use effects::*;
pub use resources::*;
pub use search::sum;
pub use star_domain::{Element, TargetSpec as Shape};
pub use state::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    Wind,
    Doctor,
    Ice,
    Shock,
    Shred,
    Energy,
    Sword,
    Medic,
    Haste,
    Burn,
    Follow,
    Advance,
    Resurge,
    Break,
    Lord,
    Mask,
    Ward,
    Chorus,
    Incense,
    Dragon,
    Rules(Rule),
}
fn support(s: Shape) -> bool {
    matches!(s, Shape::Ally | Shape::Other | Shape::Team)
}

#[derive(Clone)]
pub struct Unit {
    pub id: String,
    pub kit: Kit,
    pub shapes: [Shape; 3],
    pub params: [Vec<f64>; 4],
    pub element: Element,
    pub rank: u8,
    pub trace: [Vec<f64>; 3],
    pub enhanced: Vec<f64>,
    pub resource: Option<Resource>,
    pub path: star_domain::Path,
    pub initial_sp: u8,
    pub resistance: f64,
    pub all_damage: f64,
    pub four: u16,
    pub sets: Vec<(u16, Vec<f64>)>,
    pub card: u32,
    pub cp: Vec<f64>,
    pub hp: f64,
    pub atk: f64,
    pub base_atk: f64,
    pub base_hp: f64,
    pub spd: f64,
    pub base_spd: f64,
    pub passive: f64,
    pub cap: f64,
    pub taunt: f64,
    pub crit: f64,
    pub cd: f64,
    pub opening: f64,
    pub crit_turns: f64,
    pub regen: f64,
    pub heal: f64,
    pub hit: f64,
    pub elation: f64,
    pub be: f64,
    pub bonus: f64,
    pub basic_bonus: f64,
    pub start: f64,
    pub turn: f64,
    pub station: f64,
    pub thunder: f64,
    pub skill: f64,
    pub ult: f64,
    pub follow: f64,
    pub debuff: f64,
    pub armor: f64,
    pub base_def: f64,
    pub warrior: bool,
    pub healer: bool,
    pub support: bool,
}
#[derive(Clone)]
pub struct Monster {
    pub script: EnemyScript,
    pub id: u32,
    pub name: String,
    pub level: u16,
    pub elements: Vec<Element>,
    pub bars: Vec<f64>,
    pub speed: f64,
    pub tough: f64,
    pub armor: f64,
    pub attack: f64,
    pub resist: f64,
    pub elite: bool,
    pub proxy: bool,
}
impl Monster {
    pub fn weak(&self, e: Element) -> bool {
        self.elements.contains(&e)
    }
    pub fn breaks(&self, element: Element, phase: usize) -> (f64, f64) {
        const BASE: f64 = 3767.5533;
        let strength = 0.5 + self.tough / 40.;
        let (mult, dot) = match element {
            Element::Physical => (
                2.,
                (self.bars[phase] * if self.elite { 0.07 } else { 0.16 }).min(2. * BASE * strength),
            ),
            Element::Wind => (1.5, BASE * if self.elite { 3. } else { 1. }),
            Element::Fire => (2., BASE),
            Element::Thunder => (1., 2. * BASE),
            Element::Ice => (1., 0.),
            _ => (0.5, 0.),
        };
        (BASE * strength * mult, dot)
    }
}
#[derive(Clone)]
pub struct Wave {
    pub group: Vec<Monster>,
    pub field: usize,
    pub leader: Option<usize>,
    pub hp: f64,
    /// Optional combat-only summon template; not a reserve or objective.
    pub conquest: Option<Box<Monster>>,
    pub reinforcement: Option<Box<Monster>>,
}
#[derive(Clone)]
pub struct Job {
    pub model: u32,
    pub team: Vec<Unit>,
    pub waves: Vec<Wave>,
    pub seed: u32,
    pub sp: i32,
    pub rounds: usize,
    pub maze: bool,
    pub boss: bool,
    pub single: bool,
    pub zero: bool,
    pub clear: bool,
    pub turbulence: f64,
    pub stack_field: bool,
    pub boss_field: bool,
    pub field: usize,
    pub bonus: Vec<f64>,
    pub story_event: bool,
    pub side: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Illegal,
    Unsupported,
}
impl Job {
    fn stream_cap(team: &[Unit]) -> i32 {
        team.iter()
            .filter(|u| u.card == 23053)
            .map(|u| {
                let count = team
                    .iter()
                    .filter(|v| v.path == star_domain::Path::Elation)
                    .count();
                (count.min(u.cp[2] as usize) as f64 * u.cp[1]) as i32
            })
            .max()
            .unwrap_or(0)
    }
    pub fn sp_cap(team: &[Unit]) -> i32 {
        5 + if team.iter().any(|u| u.kit == Kit::Rules(Rule::Circuit)) {
            2
        } else {
            0
        } + team
            .iter()
            .find(|u| u.kit == Kit::Mask)
            .map_or(0, |u| u.params[3][0] as i32)
            + Self::stream_cap(team)
    }
    pub fn opening_sp(team: &[Unit]) -> i32 {
        (3 + team.iter().map(|u| i32::from(u.initial_sp)).sum::<i32>()).min(Self::sp_cap(team))
    }
    pub fn open(&self) -> Result<State<'_>, Failure> {
        if !matches!(self.model, 1..=4)
            || (self.model < 4 && self.team.iter().any(|u| matches!(u.kit, Kit::Rules(_))))
            || (self.model < 3
                && self.team.iter().any(|u| {
                    matches!(
                        u.kit,
                        Kit::Mask | Kit::Chorus | Kit::Ward | Kit::Incense | Kit::Dragon
                    )
                }))
            || !(1..=4).contains(&self.team.len())
            || self.waves.is_empty()
            || self.team.iter().any(|u| {
                !(u.spd > 0. && u.spd.is_finite() && u.cap > 0. && u.hp > 0.)
                    || (u.kit == Kit::Chorus && u.resource.is_none())
                    || u.resource.as_ref().is_some_and(|r| !r.valid(u.kit))
            })
            || self.waves.iter().any(|w| {
                !(1..=5).contains(&w.field)
                    || w.field > w.group.len()
                    || w.reinforcement.as_ref().is_some_and(|add| {
                        w.conquest.is_some()
                            || add.bars.len() != 1
                            || !add.bars[0].is_finite()
                            || add.bars[0] <= 0.
                            || !add.speed.is_finite()
                            || add.speed < 0.
                            || (add.speed == 0. && add.script != EnemyScript::Archer)
                            || !w
                                .group
                                .iter()
                                .any(|m| m.script.summons() == Some(add.script))
                    })
                    || w.conquest.as_ref().is_some_and(|add| {
                        self.model != 4
                            || !self.maze
                            || self.single
                            || w.group.len() != 1
                            || w.group[0].bars.len() != 2
                            || w.group[0].speed <= 0.
                            || add.bars.len() != 1
                            || add.bars[0] <= 0.
                            || add.speed != 0.
                    })
                    || w.group.iter().any(|m| {
                        (m.script != EnemyScript::Basic
                            && (self.model != 4
                                || !self.maze
                                || self.single
                                || w.conquest.is_some()))
                            || m.script.summons().is_some_and(|kind| {
                                w.reinforcement
                                    .as_ref()
                                    .is_none_or(|add| add.script != kind)
                            })
                            || m.bars.is_empty()
                            || m.bars.iter().any(|&h| h <= 0.)
                            || m.speed < 0.
                    })
            })
        {
            return Err(Failure::Unsupported);
        }
        Ok(State::new(self))
    }
}
#[cfg(test)]
mod tests;
