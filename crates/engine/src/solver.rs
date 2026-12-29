//! Deterministic bounded search. Only legal player decisions consume the tape budget.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchError {
    Budget,
    Cancelled,
}
pub struct Solution<'a> {
    pub state: State<'a>,
    pub expanded: usize,
    pub trials: usize,
    pub improved: bool,
}
fn priority(s: &State<'_>, c: Choice) -> f64 {
    use Action::*;
    if c.action == Wait {
        return 0.1;
    }
    if c.action == Rival {
        return 1.
            + s.allies[c.actor].dist / GAUGE
            + s.crit(c.actor).clamp(0., 1.) * s.crit_damage(c.actor);
    }
    let u = &s.job.team[c.actor];
    let shape = u.shapes[c.action as usize];
    let mut base = [2., 3., 20.][c.action as usize];
    base += f64::from(c.boost);
    if support(shape) {
        if let Kit::Rules(rule) = u.kit {
            use Rule::*;
            let r = &s.allies[c.actor].runtime;
            if c.action == Skill
                && (matches!(rule, Master | Comrade | Merit | Wish) && r.partner == Some(c.target)
                    || matches!(rule, Fortune | Matrix | Debt | Syncopation) && r.phase > 0)
            {
                return 0.;
            }
            if matches!(
                rule,
                Beatified
                    | Master
                    | Comrade
                    | Merit
                    | Wish
                    | Fever
                    | Learning
                    | Debt
                    | Fox
                    | Punchline
            ) && c.target != usize::MAX
            {
                if s.paused(c.target) || s.singing(c.target) {
                    return 0.;
                }
                let target = &s.job.team[c.target];
                return base
                    + if target.support || target.healer {
                        0.
                    } else {
                        2.
                    }
                    + s.allies[c.target].dist / GAUGE;
            }
            if matches!(rule, Weaver | Mem | Fever)
                && c.action == Skill
                && (r.clock.is_none() || rule == Fever)
            {
                return base + 2.;
            }
        }
        if u.kit == Kit::Ward && c.action == Ult {
            return base;
        }
        if u.kit == Kit::Chorus && c.action == Skill && s.allies[c.actor].fx.get(Fx::Song) > 0. {
            return 0.;
        }
        if u.kit == Kit::Mask && c.action == Skill && (c.target == c.actor || s.singing(c.target)) {
            return 0.;
        }
        if u.healer {
            let low = s
                .living()
                .filter(|&i| c.target == usize::MAX || i == c.target)
                .map(|i| s.allies[i].hp / s.job.team[i].hp)
                .fold(1., f64::min);
            if low > if c.action == Ult { 0.68 } else { 0.4 } {
                return 0.;
            }
            return base + 10. * (1. - low);
        }
        if matches!(u.kit, Kit::Energy | Kit::Advance | Kit::Mask) && c.target != usize::MAX {
            let v = &s.job.team[c.target];
            let t = &s.allies[c.target];
            if u.kit == Kit::Energy
                && ((c.action == Skill
                    && s.living().any(|i| s.allies[i].fx.get(Fx::Blessing) != 0.))
                    || (c.action == Ult && v.cap - t.energy < 25.))
            {
                return 0.;
            }
            return base
                + if v.healer || v.support { 0. } else { 2. }
                + v.atk / 3000.
                + if matches!(u.kit, Kit::Advance | Kit::Mask) {
                    t.dist / GAUGE
                } else {
                    0.
                };
        }
        if u.kit == Kit::Break
            && c.action == Skill
            && s.allies[c.actor].fx.get(Fx::Efficiency) != 0.
        {
            return 0.;
        }
        return base + 1.;
    }
    if c.action == Skill
        && u.support
        && s.sp <= s.cost(c.actor, Skill)
        && s.cost(c.actor, Skill) > 0
    {
        base -= 3.
    }
    if c.action == Basic && u.healer {
        base += 1.
    }
    if c.target == usize::MAX {
        return base + 1.;
    }
    let e = &s.enemies[c.target];
    if s.monster(c.target).weak(u.element) {
        base += 0.6;
        if e.tough <= 20. {
            base += 0.4
        }
    }
    if e.hp < 12000. {
        base += 0.3
    }
    if shape == Shape::Blast && c.target > 0 && c.target + 1 < s.enemies.len() {
        base += 0.2
    }
    base
}
fn rollout<'a>(mut s: State<'a>, cancel: &dyn Fn() -> bool) -> Result<State<'a>, SearchError> {
    while s.end == End::Playing && s.line.len() < 640 {
        if cancel() {
            return Err(SearchError::Cancelled);
        }
        let mut value = f64::NEG_INFINITY;
        let mut best = None;
        for c in s.choices() {
            let v = priority(&s, c);
            if v > value {
                best = Some(c);
                value = v
            }
        }
        s.step(best.ok_or(SearchError::Budget)?);
    }
    Ok(s)
}
pub fn quality(s: &State<'_>) -> (bool, i32, f64, i32, i32, f64) {
    let dead = (s.allies.len() - s.living().count()) as i32;
    if s.job.maze {
        (
            s.end == End::Win && (s.job.clear || dead == 0),
            0,
            s.progress(),
            -(s.rounds as i32),
            -dead,
            -s.av,
        )
    } else {
        (
            s.end != End::Loss,
            s.score().unwrap_or_default(),
            s.progress(),
            0,
            -dead,
            -s.av,
        )
    }
}
fn potential(s: &State<'_>) -> f64 {
    let energy = sum(s.living().map(|i| s.allies[i].energy / s.job.team[i].cap));
    let missing = sum(s.living().map(|i| 1. - s.allies[i].hp / s.job.team[i].hp));
    let buffs = s
        .living()
        .map(|i| {
            [Fx::Boost, Fx::Blessing, Fx::Efficiency]
                .iter()
                .filter(|&&k| s.allies[i].fx.get(k) != 0.)
                .count()
        })
        .sum::<usize>();
    let progress = s.progress();
    let cut = sum(s.enemies.iter().enumerate().filter_map(|(k, e)| {
        let max = s.monster(k).tough;
        (max > 0.).then(|| 1. - e.tough / max)
    })) / s.enemies.len().max(1) as f64;
    let [a, b, c, d, e, f] = if s.job.model >= 2 {
        [0.0015, 0.0006, 0.002, 0.00003, 0.006, 0.35]
    } else {
        [0.005, 0.002, 0.004, 0.00009, 0., 0.]
    };
    progress + a * energy + b * s.sp as f64 + c * buffs as f64
        - 0.004 * missing
        - 0.12 * (s.allies.len() - s.living().count()) as f64
        - d * s.av
        + e * cut
        + f * progress * 150. / (150. + s.av)
}
fn refine<'a>(
    root: &State<'a>,
    seed: &[Choice],
    best: &mut State<'a>,
    probes: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<usize, SearchError> {
    let mut trials = 0;
    for pass in 0..2 {
        if trials >= probes {
            break;
        }
        let mut cursor = root.clone();
        let line = if pass == 0 { seed } else { &best.line }[root.line.len()..].to_vec();
        let stride = (line.len() / 8).max(1);
        for (index, old) in line.into_iter().enumerate() {
            if pass == 0 && index >= 12 {
                break;
            }
            if pass == 0 || (index > 0 && index % stride == 0) {
                for c in cursor.choices() {
                    if c == old {
                        continue;
                    }
                    let mut branch = cursor.clone();
                    branch.step(c);
                    let next = rollout(branch, cancel)?;
                    trials += 1;
                    if next.end != End::Playing && quality(&next) > quality(best) {
                        *best = next;
                    }
                    if trials >= probes {
                        return Ok(trials);
                    }
                }
            }
            cursor.step(old);
        }
    }
    Ok(trials)
}
impl<'a> State<'a> {
    pub fn solve(
        &self,
        width: usize,
        limit: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Solution<'a>, SearchError> {
        if width > 32 || limit > 24000 || self.line.len() > 640 {
            return Err(SearchError::Budget);
        }
        if cancel() {
            return Err(SearchError::Cancelled);
        }
        let root = self.fork();
        let mut best = rollout(root.clone(), cancel)?;
        if width == 0 {
            return Ok(Solution {
                state: best,
                expanded: 0,
                trials: 0,
                improved: false,
            });
        }
        let seed = best.line.clone();
        let mut frontier = vec![root.clone()];
        let mut expanded = 0;
        while !frontier.is_empty() && expanded < limit {
            let mut batch = vec![];
            for state in &frontier {
                if cancel() {
                    return Err(SearchError::Cancelled);
                }
                if state.end != End::Playing || state.line.len() >= 640 {
                    continue;
                }
                for c in state.choices() {
                    if expanded >= limit {
                        break;
                    }
                    let mut next = state.clone();
                    next.step(c);
                    expanded += 1;
                    if next.end != End::Playing {
                        if quality(&next) > quality(&best) {
                            best = next
                        }
                    } else if best.end != End::Win
                        || next.av < best.av
                        || (state.job.maze && next.rounds <= best.rounds)
                    {
                        batch.push((potential(&next), next))
                    }
                }
            }
            batch.sort_by(|a, b| b.0.total_cmp(&a.0));
            frontier = batch.into_iter().take(width).map(|(_, s)| s).collect();
        }
        for s in frontier.into_iter().take(3) {
            let next = rollout(s, cancel)?;
            if quality(&next) > quality(&best) {
                best = next
            }
        }
        let probes = match (root.job.model, width) {
            (1, _) => 0,
            (_, 1..=3) => 8,
            (_, 4..=7) => 24,
            _ => 96,
        };
        let before = quality(&best);
        let trials = refine(&root, &seed, &mut best, probes, cancel)?;
        let improved = quality(&best) > before;
        Ok(Solution {
            state: best,
            expanded,
            trials,
            improved,
        })
    }
}
