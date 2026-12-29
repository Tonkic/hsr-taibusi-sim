use super::*;
struct Candidate {
    order: usize,
    estimate: f64,
    cone: Option<usize>,
    ids: [usize; 6],
}
impl Search<'_> {
    fn metrics(&self, mut unit: Value, row: &mut Value, stop: &dyn Fn() -> bool) -> Reply<()> {
        let mut q = self.q["scenario"].clone();
        let member = q["team"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|m| key(&m["id"]).ok().as_ref() == Some(&self.id))
            .ok_or("缺少当前角色")?;
        for k in ["energy", "hits", "rotation"] {
            if let Some(v) = member.get(k) {
                unit[k] = v.clone();
            }
        }
        *member = unit;
        let scene = Scenario::parse(self.db, &q)?;
        let mut damage = vec![];
        let mut healing = vec![];
        let mut wins = vec![];
        for seed in scene.seed..scene.seed + self.runs {
            cancel(stop)?;
            let trial = scene.trial(seed, true);
            damage.push(stat(&trial, "damage"));
            healing.push(fsum(
                trial["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| e["actor"] == self.id)
                    .map(|e| stat(e, "amount")),
            ));
            if trial["outcome"] == "win" {
                wins.push(stat(&trial, "av"));
            }
        }
        row["damage"] = json!(fsum(damage.into_iter()) / self.runs as f64);
        row["heal"] = json!(fsum(healing.into_iter()) / self.runs as f64);
        row["wins"] = json!(wins.len());
        row["win_av"] = if wins.is_empty() {
            Value::Null
        } else {
            json!(fsum(wins.iter().copied()) / wins.len() as f64)
        };
        Ok(())
    }
    fn evaluate(
        &self,
        gear: &[Value],
        cone: Option<usize>,
        stop: &dyn Fn() -> bool,
    ) -> Reply<Value> {
        let mut unit = self.build.clone();
        unit["relics"] = json!(gear);
        if let Some(i) = cone {
            unit["cone"] = self.cards[&i].item.clone();
        }
        let build = compile(self.db, &unit).map_err(|_| "配装无效，请检查部位和词条")?;
        let p = &build.stats;
        let mut score = vec![];
        let mut counts = Required::new();
        let mut valid =
            gear.len() == 6 && p.spd + EPS >= self.speed && p.crit_rate + EPS >= self.crit;
        for v in gear {
            let piece = self.scorer.piece(v, false).map_err(|_| "遗器无效")?;
            let sid = piece["set"]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or("套装无效")?;
            *counts.entry(sid).or_default() += 1;
            score.push(stat(&piece, "score"));
            valid &= self.allowed_main(&piece);
        }
        valid &= self
            .required
            .iter()
            .all(|(s, n)| counts.get(s).unwrap_or(&0) >= n);
        let tiers = self.bonuses(p.base_spd);
        let set_score = fsum(
            counts
                .iter()
                .flat_map(|(sid, n)| tiers[sid].iter().take(n / 2).map(|a| a[0])),
        );
        let score = fsum(score.into_iter()) + set_score;
        let mut row = json!({"score":score,"set_score":set_score,"valid":valid,"speed":p.spd,"crit":p.crit_rate,"atk":p.atk,"hp":p.hp,"crit_dmg":p.crit_dmg,"warnings":build.view["warnings"],"sets":counts});
        if !self.cards.is_empty() {
            let x = cone.map_or(self.base_score, |i| self.cards[&i].score);
            row["cone_index"] = json!(cone);
            row["cone_score"] = json!(x);
            row["relic_score"] = json!(score);
            row["score"] = json!(score + x);
        }
        if self.seed.is_some() {
            self.metrics(unit, &mut row, stop)?;
        }
        Ok(row)
    }
    pub(super) fn rank(&self, stop: &dyn Fn() -> bool) -> Reply<Value> {
        let groups = self.groups(stop)?;
        let mut picks = vec![];
        let mut stats = json!({});
        let mut matched = 0u64;
        let mut checked = 0u64;
        let mut elapsed = 0.;
        for (threshold, indexes) in &self.variants {
            let batch = self.enumerate(groups.clone(), *threshold, stop)?;
            if stats["original"].is_null() {
                stats = batch.stats.clone();
            }
            matched += batch.stats["matched"].as_u64().unwrap() * indexes.len().max(1) as u64;
            checked += batch.stats["checked"].as_u64().unwrap();
            elapsed += stat(&batch.stats, "search_ms");
            let mut order = indexes.clone();
            order.sort_by(|a, b| {
                self.cards[b]
                    .score
                    .total_cmp(&self.cards[a].score)
                    .then(a.cmp(b))
            });
            for (pos, (score, ids)) in batch.picks.into_iter().enumerate() {
                if order.is_empty() {
                    picks.push(Candidate {
                        order: pos,
                        estimate: score,
                        cone: None,
                        ids,
                    });
                }
                for &i in order.iter().take(self.top) {
                    picks.push(Candidate {
                        order: if self.seed.is_some() { pos } else { 0 },
                        estimate: score + self.cards[&i].score,
                        cone: Some(i),
                        ids,
                    });
                }
            }
        }
        if !self.cards.is_empty() {
            stats["cones"] = json!(self.cards.len());
            stats["groups"] = json!(self.variants.len());
        }
        stats["matched"] = json!(matched);
        stats["checked"] = json!(checked);
        stats["search_ms"] = json!(elapsed);
        picks.sort_by(|a, b| {
            a.order
                .cmp(&b.order)
                .then(b.estimate.total_cmp(&a.estimate))
                .then(a.cone.cmp(&b.cone))
                .then(a.ids.cmp(&b.ids))
        });
        let current = self.evaluate(
            list(&self.q["build"], "relics").map_err(|_| "当前配装无效")?,
            None,
            stop,
        )?;
        let base = stat(&current, self.mode);
        let mut rows = vec![];
        for c in picks.into_iter().take(self.top) {
            cancel(stop)?;
            let gear = c.ids.map(|i| self.items[i]["item"].clone());
            let mut row = self.evaluate(&gear, c.cone, stop)?;
            if row["valid"] != true {
                return Err("候选与面板约束不一致，已停止推荐".into());
            }
            row["indexes"] = json!(c.ids);
            row["lift"] = if base == 0. {
                Value::Null
            } else {
                json!((stat(&row, self.mode) - base) / base.abs())
            };
            rows.push((row, c.cone, c.ids));
        }
        let av = |v: &Value| v["win_av"].as_f64().unwrap_or(f64::INFINITY);
        rows.sort_by(|(a, ca, ia), (b, cb, ib)| {
            stat(b, self.mode)
                .total_cmp(&stat(a, self.mode))
                .then(stat(b, "wins").total_cmp(&stat(a, "wins")))
                .then(av(a).total_cmp(&av(b)))
                .then(stat(b, "score").total_cmp(&stat(a, "score")))
                .then(ca.cmp(cb))
                .then(ia.cmp(ib))
        });
        let evaluated = rows.len();
        let results: Vec<_> = rows.into_iter().take(5).map(|x| x.0).collect();
        Ok(
            json!({"current":current,"results":results,"evaluated":evaluated,"objective":self.mode,"runs":if self.seed.is_some(){self.runs}else{0},"seed":self.seed,"search":stats}),
        )
    }
}
