use super::*;
use matching::{assign, Row};
use star_domain::{equipment::Slot, Element};
use star_engine::{sum, Kit, Shape};
type Matrix = Vec<Vec<Row>>;
type Selection = Vec<Vec<usize>>;
pub(super) struct Outfit {
    pub title: &'static str,
    pub chosen: Vec<Vec<usize>>,
    pub score: f64,
    pub fours: usize,
    pub pairs: usize,
}
struct Offer {
    priority: f64,
    credit: f64,
    member: usize,
    rows: Vec<(usize, Row)>,
}
fn select(matrix: &Matrix) -> Result<Selection> {
    matrix
        .iter()
        .map(|rows| {
            assign(&rows.iter().collect::<Vec<_>>())
                .ok_or(Invalid("缺少可独占的六部位遗器，请调整队伍或借用范围"))
        })
        .collect()
}
fn best(row: &Row) -> f64 {
    row.values().copied().fold(f64::NEG_INFINITY, f64::max)
}
impl Stock<'_> {
    fn bonus(&self, i: usize, sid: &str, count: usize) -> f64 {
        let m = &self.members[i];
        sum(self.db.tables().sets[sid]
            .properties
            .iter()
            .take(count / 2)
            .flatten()
            .map(|p| m.scorer.set_value(p.stat, p.value, m.unit.base_spd)))
    }
    fn suitable(&self, i: usize, sid: u16, n: usize) -> bool {
        use Kit::*;
        let m = &self.members[i];
        let u = m.unit;
        let support = u.support || u.healer;
        match sid {
            115 | 120 | 315 => {
                matches!(u.kit, Ice | Lord | Follow) || (u.kit == Advance && u.rank >= 4)
            }
            318 => u.kit == Lord,
            314 => self
                .members
                .iter()
                .any(|x| x.side == m.side && x.path == m.path && x.unit.id != u.id),
            306 | 309 | 311 => !support,
            317 => m.pos != 0,
            _ if n != 4 => true,
            121 => matches!(u.shapes[1], Shape::Ally | Shape::Other) || u.shapes[2] == Shape::Ally,
            114 | 118 => matches!(u.shapes[2], Shape::Team | Shape::Ally),
            101 => u.healer,
            116 => matches!(u.kit, Shock | Burn | Follow | Haste),
            104 => u.element == Element::Ice,
            105 => u.element == Element::Physical,
            107 => u.element == Element::Fire,
            109 => u.element == Element::Thunder,
            110 | 111 | 106 => true,
            _ => !support,
        }
    }
    fn bundles(&self, matrix: &Matrix, sets: &[&str]) -> Result<Selection> {
        let mut active = matrix.clone();
        let mut selection = select(matrix)?;
        let mut taken = BTreeSet::new();
        let pairs: &[&[usize]] = &[&[0, 1], &[0, 2], &[0, 3], &[1, 2], &[1, 3], &[2, 3]];
        for (groups, extra) in [
            (&[&[0, 1, 2, 3][..]][..], 7.),
            (pairs, 0.),
            (&[&[4, 5][..]][..], 2.5),
        ] {
            let mut offers = vec![];
            for (i, _) in self.members.iter().enumerate() {
                self.check()?;
                for &positions in groups {
                    if positions.iter().any(|&p| taken.contains(&(i, p))) {
                        continue;
                    }
                    let mut buckets = BTreeMap::<&str, Vec<(usize, Row)>>::new();
                    for &p in positions {
                        for (&j, &score) in &matrix[p][i] {
                            let bucket = buckets.entry(sets[j]).or_default();
                            if bucket.last().is_none_or(|(k, _)| *k != p) {
                                bucket.push((p, Row::new()));
                            }
                            bucket.last_mut().unwrap().1.insert(j, score);
                        }
                    }
                    for (sid, rows) in buckets {
                        let n = positions.len();
                        if rows.len() != n {
                            continue;
                        }
                        let id = sid.parse().map_err(|_| Unsupported)?;
                        if !crate::content::battle::known_set(id) || !self.suitable(i, id, n) {
                            continue;
                        }
                        let credit = self.bonus(i, sid, n) + extra;
                        if credit <= 0. {
                            continue;
                        }
                        let priority =
                            credit + sum(rows.iter().map(|(p, r)| best(r) - best(&matrix[*p][i])));
                        if priority >= 0. {
                            offers.push(Offer {
                                priority,
                                credit,
                                member: i,
                                rows,
                            });
                        }
                    }
                }
            }
            offers.sort_by(|a, b| b.priority.total_cmp(&a.priority));
            for offer in offers {
                self.check()?;
                let i = offer.member;
                if offer.rows.iter().any(|(p, _)| taken.contains(&(i, *p))) {
                    continue;
                }
                let mut replacement = vec![];
                let mut loss = 0.;
                for (p, row) in &offer.rows {
                    let mut pool = active[*p].iter().collect::<Vec<_>>();
                    pool[i] = row;
                    let Some(next) = assign(&pool) else { break };
                    loss += sum(active[*p]
                        .iter()
                        .zip(&selection[*p])
                        .zip(&next)
                        .map(|((r, x), y)| r[x] - r[y]));
                    if loss > offer.credit + 1e-9 {
                        break;
                    }
                    replacement.push(next);
                }
                if replacement.len() == offer.rows.len() {
                    for ((p, row), next) in offer.rows.into_iter().zip(replacement) {
                        active[p][i] = row;
                        selection[p] = next;
                        taken.insert((i, p));
                    }
                }
            }
        }
        Ok(selection)
    }
    pub(super) fn outfits(&self) -> Result<Vec<Outfit>> {
        let mut rows = vec![vec![Row::new(); self.members.len()]; 6];
        let mut tempo = rows.clone();
        let mut sets = vec![];
        for (j, e) in self.items.iter().enumerate() {
            self.check()?;
            let item = &e["item"];
            let meta = self
                .db
                .tables()
                .relics
                .get(&key(&item["id"])?)
                .ok_or(Invalid("未知遗器"))?;
            let pos = Slot::ALL
                .iter()
                .position(|&s| s == meta.slot)
                .ok_or(Unsupported)?;
            sets.push(meta.set_id.as_str());
            for (i, m) in self.members.iter().enumerate() {
                if !self.allowed(e, i) {
                    continue;
                }
                let piece = m.scorer.piece(item, false)?;
                let score = piece["score"].as_f64().ok_or(Unsupported)?;
                let support = m.unit.support || m.unit.healer;
                let pace = score
                    + if support { 0.32 } else { 0.15 } * piece["speed"].as_f64().unwrap()
                    + if support && piece["main"] == "SPRatioBase" {
                        3.
                    } else {
                        0.
                    };
                rows[pos][i].insert(j, score);
                tempo[pos][i].insert(j, pace);
            }
        }
        let mut plans = vec![];
        let mut seen = BTreeSet::new();
        for (title, picks) in [
            ("散件评分", select(&rows)?),
            ("成套优先", self.bundles(&rows, &sets)?),
            ("配速充能", self.bundles(&tempo, &sets)?),
        ] {
            if !seen.insert(picks.clone()) {
                continue;
            }
            let mut plan = Outfit {
                title,
                chosen: vec![],
                score: 0.,
                fours: 0,
                pairs: 0,
            };
            for (i, _) in self.members.iter().enumerate() {
                let chosen: Vec<_> = picks.iter().map(|p| p[i]).collect();
                plan.score += sum(chosen.iter().enumerate().map(|(p, j)| rows[p][i][j]));
                let mut counted = BTreeSet::new();
                for &j in &chosen {
                    let sid = sets[j];
                    if !counted.insert(sid) {
                        continue;
                    }
                    let n = chosen.iter().filter(|&&k| sets[k] == sid).count();
                    if n >= 2 {
                        plan.score += self.bonus(i, sid, n);
                        plan.fours += usize::from(n >= 4);
                        plan.pairs += usize::from(sets[chosen[4]] == sid);
                    }
                }
                plan.chosen.push(chosen);
            }
            plans.push(plan);
        }
        Ok(plans)
    }
}
