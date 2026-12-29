use super::*;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Skill,
    Ult,
    Targets,
    Decay,
    SwordProc,
    Breaks,
    Release,
    Follow,
    SummonEnd,
}
#[derive(Clone, Copy)]
pub enum Op {
    Add(i32),
    Set(u16),
}
#[derive(Clone)]
pub struct Resource {
    pub key: &'static str,
    pub label: &'static str,
    pub charge: bool,
    pub cap: u16,
    pub initial: u16,
    pub events: Vec<(Event, Op)>,
    pub clock: Option<(f64, f64)>,
}
impl Resource {
    pub fn speed(&self, n: usize) -> Option<f64> {
        if n == 0 && self.initial == 0 {
            return None;
        }
        self.clock
            .map(|(base, per)| base + (n as f64 - f64::from(self.initial)) * per)
    }
    pub fn valid(&self, kit: Kit) -> bool {
        // A zero-distance concerto must deactivate its own clock before
        // scheduling resumes. Reject a malformed transition before play.
        if kit == Kit::Chorus
            && !(self.clock.is_some()
                && self.initial == 0
                && self.cap == 1
                && self.events.len() == 2
                && self
                    .events
                    .iter()
                    .any(|x| matches!(x, (Event::Ult, Op::Set(1))))
                && self
                    .events
                    .iter()
                    .any(|x| matches!(x, (Event::SummonEnd, Op::Set(0)))))
        {
            return false;
        }
        self.initial <= self.cap
            && self.cap != 0
            && self.events.iter().enumerate().all(|(idx, (event, op))| {
                !self.events[..idx].iter().any(|x| x.0 == *event)
                    && match op {
                        Op::Set(x) => *x <= self.cap,
                        Op::Add(x) => x.unsigned_abs() <= 65535,
                    }
            })
            && (self.clock.is_none()
                || (!self.charge
                    && matches!(kit, Kit::Lord | Kit::Incense | Kit::Chorus)
                    && [usize::from(self.initial == 0), self.cap as usize]
                        .into_iter()
                        .all(|n| self.speed(n).is_some_and(|s| s > 0. && s.is_finite()))))
    }
}
#[derive(Clone, Debug)]
pub struct ResourceChange {
    pub actor: usize,
    pub event: Event,
    pub before: usize,
    pub after: usize,
    pub overflow: usize,
    pub av: f64,
}
impl State<'_> {
    pub(crate) fn resource(&mut self, i: usize, event: Event, count: usize) -> bool {
        let Some(r) = &self.job.team[i].resource else {
            return false;
        };
        let Some((_, op)) = r.events.iter().find(|x| x.0 == event) else {
            return false;
        };
        let slot = if r.charge {
            &mut self.allies[i].charge
        } else {
            &mut self.allies[i].meter
        };
        let before = *slot;
        let raw = match *op {
            Op::Add(delta) => before as i64 + count as i64 * i64::from(delta),
            Op::Set(n) => i64::from(n),
        };
        let after = raw.clamp(0, i64::from(r.cap)) as usize;
        *slot = after;
        if self.record {
            self.resources.push(ResourceChange {
                actor: i,
                event,
                before,
                after,
                overflow: (raw - i64::from(r.cap)).max(0) as usize,
                av: self.av,
            });
        }
        after == r.cap as usize
    }
}
