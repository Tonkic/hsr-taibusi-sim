//! Ordered active effects, with refresh identity and an optional per-decision journal.
use super::Action;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fx {
    Atk,
    Boost,
    Crit,
    Speed,
    Penetrate,
    Efficiency,
    SkillUp,
    Blessing,
    Rain,
    Aura,
    SwordAtk,
    WindAtk,
    AdvanceBuff,
    FieldBuff,
    Resurge,
    Haste,
    SwordSpeed,
    Weak,
    Slow,
    Dot,
    Shock,
    Burn,
    CardCd,
    TraceSpeed,
    TraceAtk,
    TraceCrit,
    Survive,
    CardDmg,
    NextDmg,
    Web,
    Ember,
    Spark,
    Plum,
    SoulDmg,
    SoulAtk,
    SoulSpeed,
    SoulRain,
    Shielded,
    IceWeak,
    SoulBreak,
    CardCrit,
    SetSpeed,
    SetBreak,
    SetCd,
    SetUlt,
    SetAtk,
    FieldCd,
    Ensnare,
    CardAtk,
    CardSpeed,
    SetCrit,
    Dream,
    Cipher,
    Trick,
    WardAtk,
    Song,
    Befog,
    Barrier,
    Vulnerable,
    Frozen,
    Shear,
    Bleed,
    Arcane,
    Ash,
    Tide,
    DotAmp,
    Marked,
    BreakAmp,
    Exposed,
    Implanted,
    Focus,
    Inspire,
    Momentum,
    Grit,
    Harmony,
    Reprieve,
    Oath,
    Vigil,
    SuperBreak,
    Flash,
    Fracture,
    Endurance,
    ChorusHit,
    Synergy,
    Courage,
    Burdened,
    Mastery,
    DebtSpeed,
    Fervor,
    Resonant,
    ShieldTaunt,
    Rime,
    ThunderCore,
    RhythmAtk,
    RhythmCd,
    Mirage,
    FurnaceMark,
    NewVoice,
    Coffin,
    DreamStage,
    ActorCd,
    PearlMark,
    GoodShow,
    Mushroom,
    Lucky,
    Prizes,
    Rainfall,
    Ignition,
    Spotlight,
    SparkCrit,
    FlowerSeason,
    Melody,
    Pioneer,
    EffectResDown,
    Midsummer,
    JokeGate,
    Ovation,
    ResonantJoy,
    SummerIgnore,
    ReturnedAtk,
    FeastDef,
    SweepVuln,
}
const _: () = assert!((Fx::SweepVuln as u8) < 128);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    Action(Action),
    Talent,
    Trace,
    Card,
    Set,
    Soul,
    Field,
    Break,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub key: Fx,
    pub value: f64,
    pub turns: u16,
    pub source: usize,
    pub cause: Cause,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Apply,
    Refresh,
    Tick,
    Extend,
    Transfer,
    Expire,
    Remove,
    Trigger,
    Phase,
    Depart,
}
#[derive(Clone, Copy, Debug)]
pub struct EffectChange {
    pub target: Subject,
    pub effect: Effect,
    pub kind: Change,
    pub previous: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Ally(usize),
    Enemy(usize),
}
#[derive(Clone, Default)]
pub struct Effects {
    pub items: Vec<Effect>,
    changed: u128,
}
impl Effects {
    pub(crate) fn negatives(&self) -> usize {
        self.items.iter().filter(|e| e.key != Fx::Rime).count()
    }
    pub fn find(&self, key: Fx) -> Option<Effect> {
        self.items.iter().find(|e| e.key == key).copied()
    }
    pub fn get(&self, key: Fx) -> f64 {
        self.find(key).map_or(0., |e| e.value)
    }
    pub fn source(&self, key: Fx) -> usize {
        self.find(key).unwrap().source
    }
    pub fn any(&self) -> bool {
        !self.items.is_empty()
    }
    pub fn begin(&mut self) {
        self.changed = 0;
    }
    pub fn unchanged(&self, key: Fx) -> bool {
        self.changed & (1 << key as u8) == 0
    }
    pub fn set(&mut self, e: Effect, reorder: bool) {
        self.changed |= 1 << e.key as u8;
        if let Some(idx) = self.items.iter().position(|x| x.key == e.key) {
            if e.turns > 0 && !reorder {
                self.items[idx] = e;
                return;
            }
            self.items.remove(idx);
        }
        if e.turns > 0 {
            self.items.push(e);
        }
    }
}
use super::State;
impl State<'_> {
    fn subject(&self, target: Subject) -> Subject {
        match target {
            Subject::Enemy(k) => Subject::Enemy(self.enemies[k].serial),
            _ => target,
        }
    }
    pub fn fx(&self, target: Subject) -> &Effects {
        match target {
            Subject::Ally(i) => &self.allies[i].fx,
            Subject::Enemy(k) => &self.enemies[k].fx,
        }
    }
    fn change(&mut self, t: Subject, e: Effect, kind: Change, previous: u16) {
        if self.record {
            self.changes.push(EffectChange {
                target: self.subject(t),
                effect: e,
                kind,
                previous,
            });
        }
        if kind == Change::Trigger {
            return;
        }
        let mut next = e;
        if matches!(
            kind,
            Change::Remove | Change::Expire | Change::Transfer | Change::Phase | Change::Depart
        ) {
            next.turns = 0;
        }
        let fx = match t {
            Subject::Ally(i) => &mut self.allies[i].fx,
            Subject::Enemy(k) => &mut self.enemies[k].fx,
        };
        fx.set(
            next,
            kind == Change::Refresh && matches!(e.key, Fx::Atk | Fx::Blessing),
        );
    }
    pub(crate) fn remove(&mut self, t: Subject, key: Fx, kind: Change) {
        if let Some(e) = self.fx(t).find(key) {
            self.change(t, e, kind, 0);
        }
    }
    pub(crate) fn clear_effects(&mut self, t: Subject, kind: Change) {
        for e in self.fx(t).items.clone() {
            self.change(t, e, kind, 0);
        }
    }
    pub(crate) fn apply(
        &mut self,
        t: Subject,
        key: Fx,
        value: f64,
        turns: f64,
        source: usize,
        cause: Cause,
    ) {
        if matches!(key, Fx::Atk | Fx::Blessing) {
            for j in 0..self.allies.len() {
                if t != Subject::Ally(j) {
                    self.remove(Subject::Ally(j), key, Change::Transfer);
                }
            }
        }
        if self.job.model == 4 && matches!(t, Subject::Enemy(_)) && turns > 0. && key != Fx::Rime {
            self.negative_event = true;
            if let Some(u) = self.job.team.get(source).filter(|u| u.four == 117) {
                let x = u.suit();
                self.apply(
                    Subject::Ally(source),
                    Fx::Pioneer,
                    x[0],
                    x[5],
                    source,
                    Cause::Set,
                );
            }
        }
        let previous = self.fx(t).find(key).map_or(0, |e| e.turns);
        if turns <= 0. {
            self.remove(t, key, Change::Remove);
            return;
        }
        self.change(
            t,
            Effect {
                key,
                value,
                turns: turns as u16,
                source,
                cause,
            },
            if previous == 0 {
                Change::Apply
            } else {
                Change::Refresh
            },
            previous,
        );
    }
    pub(crate) fn tick(&mut self, t: Subject) {
        for e in self.fx(t).items.clone() {
            if !self.fx(t).unchanged(e.key)
                || (self.job.model >= 2
                    && matches!(
                        e.key,
                        Fx::Aura
                            | Fx::FieldBuff
                            | Fx::Efficiency
                            | Fx::Penetrate
                            | Fx::Dream
                            | Fx::Song
                    ))
            {
                continue;
            }
            self.tick_one(t, e);
        }
    }
    pub(crate) fn tick_one(&mut self, t: Subject, e: Effect) {
        if e.turns <= 1 {
            self.change(t, e, Change::Expire, 0);
        } else {
            self.change(
                t,
                Effect {
                    turns: e.turns - 1,
                    ..e
                },
                Change::Tick,
                e.turns,
            );
        }
    }
    pub(crate) fn trigger(&mut self, t: Subject, key: Fx) -> Option<Effect> {
        let e = self.fx(t).find(key).filter(|e| e.value != 0.)?;
        self.change(t, e, Change::Trigger, 0);
        Some(e)
    }
    pub(crate) fn extend(&mut self, t: Subject, key: Fx, n: f64) {
        if let Some(e) = self.fx(t).find(key) {
            self.change(
                t,
                Effect {
                    turns: e.turns + n as u16,
                    ..e
                },
                Change::Extend,
                e.turns,
            );
        }
    }
}
