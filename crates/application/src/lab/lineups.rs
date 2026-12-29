//! Price tiers, stable lineup ordering and disjoint joins. A shortlist is never a score.
use super::*;
use star_engine::Unit;
use std::collections::HashSet;
pub(super) type Team = Vec<usize>;
pub(super) type Lineup = Vec<Team>;
pub(super) struct Pick {
    pub unit: Unit,
    pub variant: usize,
    pub bit: u128,
    pub cost: usize,
    pub role: &'static str,
}
#[derive(Clone)]
struct Row {
    merit: f64,
    mask: u128,
    team: Team,
}
type Group = Vec<(usize, Vec<Row>)>;
fn value(pool: &[Pick], team: &Team, job: &Job) -> f64 {
    let count = job.waves.iter().map(|w| w.group.len()).sum::<usize>();
    let mut v = 0.;
    let mut supports = 0i32;
    let mut healers = 0i32;
    for &i in team {
        let u = &pool[i].unit;
        let dps = u.atk * u.spd * (1. + u.crit.min(1.) * u.cd) / 1e6;
        let mut weight = 0.;
        for m in job.waves.iter().flat_map(|w| &w.group) {
            if m.weak(u.element) {
                weight += 1. / count as f64
            }
        }
        v += weight * if job.boss { 1.4 } else { 0.65 };
        v += dps
            * match pool[i].role {
                "群攻" if !job.maze && !job.boss => 1.75,
                "辅助" => {
                    supports += 1;
                    0.55
                }
                "治疗" => {
                    healers += 1;
                    0.15
                }
                _ => 1.,
            };
    }
    v += supports.min(1) as f64 * 0.85 - (supports - 2).max(0) as f64 * 0.6;
    v - (healers - 1).max(0) as f64 * 1.5
}
fn combinations(
    left: usize,
    start: usize,
    n: usize,
    ids: &mut Vec<usize>,
    emit: &mut impl FnMut(&[usize]),
) {
    if left == 0 {
        emit(ids);
        return;
    }
    for i in start..=n - left {
        ids.push(i);
        combinations(left - 1, i + 1, n, ids, emit);
        ids.pop();
    }
}
pub(super) struct Groups {
    rows: Vec<Group>,
    depth: usize,
}
impl Groups {
    pub fn new(
        pool: &[Pick],
        jobs: &[Job],
        cap: usize,
        depth: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let sides = jobs.len();
        let mut rows: Vec<Group> = vec![vec![]; sides];
        let mut choices: Vec<Vec<usize>> = vec![];
        for (i, p) in pool.iter().enumerate() {
            if p.variant == 0 {
                choices.push(vec![])
            }
            choices.last_mut().unwrap().push(i)
        }
        if choices.len() < sides {
            return Err(Error::Message(format!(
                "可用角色不足，{sides} 队至少需要 {sides} 名不同角色"
            )));
        }
        for size in 1..=4.min(choices.len() - sides + 1) {
            if cancel() {
                return Err(Unsupported);
            }
            combinations(size, 0, choices.len(), &mut vec![], &mut |ids| {
                let variants = ids.iter().map(|&k| choices[k].len()).product::<usize>();
                for mut idx in 0..variants {
                    let mut team = vec![0; size];
                    for (j, &k) in ids.iter().enumerate().rev() {
                        team[j] = choices[k][idx % choices[k].len()];
                        idx /= choices[k].len();
                    }
                    let price = cost(pool, &team);
                    if price > cap {
                        continue;
                    }
                    let mask = mask(pool, &team);
                    for (group, job) in rows.iter_mut().zip(jobs) {
                        let k = group.iter().position(|x| x.0 == price).unwrap_or_else(|| {
                            group.push((price, vec![]));
                            group.len() - 1
                        });
                        group[k].1.push(Row {
                            merit: value(pool, &team, job),
                            mask,
                            team: team.clone(),
                        });
                    }
                }
            });
        }
        for group in &mut rows {
            for (_, r) in group {
                r.sort_by(|a, b| b.merit.total_cmp(&a.merit))
            }
        }
        Ok(Self { rows, depth })
    }
    pub fn tier(&self, price: usize) -> Vec<Lineup> {
        let depth = self.depth;
        let rows = |side: usize, price: usize| {
            self.rows[side]
                .iter()
                .find(|x| x.0 == price)
                .map_or(&[][..], |x| x.1.as_slice())
        };
        let mut pairs: Vec<(f64, Vec<&Row>)> = vec![];
        match self.rows.len() {
            1 => {
                for a in rows(0, price).iter().take(depth) {
                    pairs.push((a.merit, vec![a]));
                }
            }
            2 => {
                for cost in 0..=price {
                    let (up, down) = (rows(0, cost), rows(1, price - cost));
                    for (first, second, reverse) in [(up, down, false), (down, up, true)] {
                        for a in first.iter().take(depth * 3) {
                            for b in second.iter().filter(|b| a.mask & b.mask == 0).take(2) {
                                pairs.push((
                                    a.merit + b.merit,
                                    if reverse { vec![b, a] } else { vec![a, b] },
                                ))
                            }
                        }
                    }
                }
            }
            _ => {
                for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
                    for (ca, ra) in &self.rows[i] {
                        for (cb, rb) in &self.rows[j] {
                            let Some(cc) = price.checked_sub(ca + cb) else {
                                continue;
                            };
                            let rc = rows(k, cc);
                            if rc.is_empty() {
                                continue;
                            }
                            for a in ra.iter().take(depth) {
                                for b in rb.iter().filter(|b| a.mask & b.mask == 0).take(2) {
                                    if let Some(c) =
                                        rc.iter().find(|c| (a.mask | b.mask) & c.mask == 0)
                                    {
                                        let mut line = vec![a; 3];
                                        line[j] = b;
                                        line[k] = c;
                                        pairs.push((a.merit + b.merit + c.merit, line))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut seen = HashSet::new();
        let mut sets = HashSet::new();
        let mut picks = vec![];
        let mut alts = vec![];
        for (_, pair) in pairs {
            let line = pair.iter().map(|r| r.team.clone()).collect::<Lineup>();
            if !seen.insert(line.clone()) {
                continue;
            }
            if sets.insert(pair.iter().map(|r| r.mask).collect::<Vec<_>>()) {
                picks.push(line)
            } else {
                alts.push(line)
            }
            if picks.len() == depth {
                break;
            }
        }
        picks.extend(alts);
        picks.truncate(depth);
        picks
    }
}
pub(super) fn cost(pool: &[Pick], team: &Team) -> usize {
    team.iter().map(|&k| pool[k].cost).sum()
}
pub(super) fn mask(pool: &[Pick], team: &Team) -> u128 {
    team.iter().fold(0, |m, &k| m | pool[k].bit)
}
