use super::*;
use std::collections::HashMap;
#[derive(Clone, Copy, Default)]
pub(super) struct Cards {
    pub score: f64,
    pub picks: [usize; 12],
}
// Keep insertion order for ties. Replacing a value must not move the key.
#[derive(Default)]
struct Frontier {
    index: HashMap<(usize, usize), usize>,
    rows: Vec<((usize, usize), Cards)>,
}
impl Frontier {
    fn offer(&mut self, key: (usize, usize), value: Cards) {
        if let Some(&k) = self.index.get(&key) {
            if self.rows[k].1.score < value.score {
                self.rows[k].1 = value;
            }
        } else {
            self.index.insert(key, self.rows.len());
            self.rows.push((key, value));
        }
    }
    fn start() -> Self {
        let mut f = Self::default();
        f.offer((0, 0), Cards::default());
        f
    }
}
impl Stock<'_> {
    pub(super) fn cards(&self, copies: bool) -> Result<BTreeMap<usize, Cards>> {
        let t = self.db.tables();
        let mut groups = Vec::<(star_domain::Path, Vec<usize>)>::new();
        let mut bare = vec![];
        for (i, m) in self.members.iter().enumerate() {
            if let Some((_, ids)) = groups.iter_mut().find(|(p, _)| *p == m.path) {
                ids.push(i)
            } else {
                groups.push((m.path, vec![i]))
            }
            bare.push(compile(self.db, &m.base)?.stats);
        }
        let mut costs = Frontier::start();
        let mut cache = HashMap::new();
        for (path, members) in groups {
            let mut dp = Frontier::start();
            for (j, e) in self.cones.iter().enumerate() {
                self.check()?;
                if !members.iter().any(|&i| self.allowed(e, i)) {
                    continue;
                }
                let item = normalize_cone(t, &e["item"])?;
                let meta = t
                    .light_cones
                    .get(item["id"].as_str().unwrap())
                    .ok_or(Invalid("无效光锥"))?;
                if meta.path != path {
                    continue;
                }
                let price = if meta.rarity != 5 {
                    0
                } else if copies {
                    item["rank"].as_u64().unwrap() as usize
                } else {
                    1
                };
                // Every transition for a card reads the same pre-card snapshot.
                let old = dp.rows.clone();
                for (idx, &i) in members.iter().enumerate() {
                    if !self.allowed(e, i) {
                        continue;
                    }
                    let m = &self.members[i];
                    let key = (i, item.to_string());
                    let value = if let Some(&v) = cache.get(&key) {
                        v
                    } else {
                        let mut spec = m.base.clone();
                        spec["cone"] = item.clone();
                        let value = m
                            .scorer
                            .cone_value(&bare[i], &compile(self.db, &spec)?.stats);
                        cache.insert(key, value);
                        value
                    };
                    let bit = 1 << idx;
                    for &((mask, cost), mut plan) in &old {
                        if mask & bit != 0 {
                            continue;
                        }
                        plan.score += value;
                        plan.picks[i] = j;
                        dp.offer((mask | bit, cost + price), plan);
                    }
                }
            }
            let mut joint = Frontier::default();
            for ((_, g), plan) in costs.rows {
                for &((mask, h), addition) in &dp.rows {
                    if mask != (1 << members.len()) - 1 {
                        continue;
                    }
                    let mut merged = plan;
                    merged.score += addition.score;
                    for &i in &members {
                        merged.picks[i] = addition.picks[i];
                    }
                    joint.offer((0, g + h), merged);
                }
            }
            if joint.rows.is_empty() {
                let names = members
                    .iter()
                    .map(|&i| self.members[i].name)
                    .collect::<Vec<_>>()
                    .join("、");
                return Err(Message(format!("同命途光锥不足或归属受限：{names}")));
            }
            costs = joint;
        }
        Ok(costs.rows.into_iter().map(|((_, g), c)| (g, c)).collect())
    }
}
