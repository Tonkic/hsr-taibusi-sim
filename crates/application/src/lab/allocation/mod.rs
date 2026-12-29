//! Inventory assignment returns proposals, never a combat verdict or a mutation of the input.
mod cards;
pub(crate) mod matching;
mod outfits;
use super::*;
use crate::equipment::{
    build::{compile, key},
    inventory::{baseline, normalize_cone},
    scoring::Scorer,
};
use star_domain::{equipment::Stat, Path};
use std::collections::BTreeMap;
use view::round;
struct Member<'a> {
    unit: &'a star_engine::Unit,
    name: &'a str,
    path: Path,
    base: Value,
    scorer: Scorer<'a>,
    side: usize,
    pos: usize,
}
struct Stock<'a> {
    db: &'a dyn BuildSource,
    items: &'a [Value],
    cones: &'a [Value],
    members: Vec<Member<'a>>,
    borrow: bool,
    unknown: bool,
    cancel: &'a dyn Fn() -> bool,
}
impl Stock<'_> {
    fn check(&self) -> Result<()> {
        if (self.cancel)() {
            Err(Unsupported)
        } else {
            Ok(())
        }
    }
    fn allowed(&self, entry: &Value, i: usize) -> bool {
        let owner = &entry["owner"];
        entry["conflict"] != true
            && (self.unknown || entry["unidentified_owner"] != true)
            && (self.borrow || owner.is_null() || owner == "" || owner == &self.members[i].unit.id)
    }
    fn build(&self, gold: usize, cards: &cards::Cards, plan: &outfits::Outfit) -> Result<Value> {
        let mut worn = json!({});
        let mut members = vec![];
        let t = self.db.tables();
        for (i, m) in self.members.iter().enumerate() {
            self.check()?;
            let idx = cards.picks[i];
            let card = &self.cones[idx];
            let cone = normalize_cone(t, &card["item"])?;
            let id = &m.unit.id;
            let relics: Vec<_> = plan.chosen[i]
                .iter()
                .map(|&j| {
                    let mut item = json!({});
                    for field in ["id", "level", "main", "subs"] {
                        if let Some(x) = self.items[j]["item"].get(field) {
                            item[field] = x.clone();
                        }
                    }
                    item
                })
                .collect();
            let mut spec = m.base.clone();
            spec["cone"] = cone.clone();
            spec["relics"] = Value::Array(relics);
            let panel = compile(self.db, &spec)?;
            let sets = panel
                .sets
                .iter()
                .filter(|(_, n)| *n >= 2)
                .map(|(sid, n)| format!("{} ×{}", t.sets[sid].name_zh, if *n >= 4 { 4 } else { 2 }))
                .collect::<Vec<_>>();
            worn[id] = json!({"id":id,"eidolon":m.unit.rank,"cone":cone,"relics":spec["relics"]});
            members.push(json!({"id":id,"speed":round(panel.stats.spd,2),"regen":round(100.*(1.+panel.stats.mods.get(Stat::SPRatioBase)),2),"sets":sets,"cone":idx,"name":t.light_cones[cone["id"].as_str().unwrap()].name,"level":cone["level"],"rank":cone["rank"],"unknown":card["unidentified_owner"]==true,"relics":plan.chosen[i]}));
        }
        Ok(
            json!({"gold":gold,"score":cards.score+plan.score,"members":members,"worn":worn,"style":plan.title,"fours":plan.fours,"planars":plan.pairs}),
        )
    }
}
impl Lab {
    pub(super) fn allocate(
        &self,
        e: &Encounter<'_>,
        stage: &Stage,
        q: &Value,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Value> {
        if stage.model < 2 || q["equipment"] != "inventory" {
            return Err(Invalid("请在新版阵容中选择库存穿戴"));
        }
        if let Some(lines) = q.get("lines") {
            for x in array(lines)? {
                if !array(x)?.is_empty() {
                    return Err(Invalid("分配装备需从开局重算"));
                }
            }
        }
        let teams = self.fights(e, stage, q)?;
        let db = self.db.as_ref();
        let mut members = vec![];
        let mut cost = 0;
        for (side, team) in teams.iter().enumerate() {
            for (pos, unit) in team.job.team.iter().enumerate() {
                let id = &unit.id;
                let c = db.definition(id).ok_or(Unsupported)?;
                cost += usize::from(c.rarity == 5) * (1 + usize::from(unit.rank));
                members.push(Member {
                    unit,
                    name: &c.name,
                    path: c.path,
                    base: baseline(db, id)?,
                    scorer: Scorer::new(db, id, &Value::Null).map_err(Message)?,
                    side,
                    pos,
                });
            }
        }
        let cap = integer(q.get("cap"), 8, 0, if teams.len() == 3 { 144 } else { 96 })? as usize;
        if cap < cost {
            return Err(Message(format!("当前角色含星魂需要 {cost} 金，已超出上限")));
        }
        let flag = |k: &str| {
            q.get(k)
                .map_or(Ok(false), |x| x.as_bool().ok_or(Invalid("借用设置错误")))
        };
        let stock = Stock {
            db,
            members,
            borrow: flag("borrow")?,
            unknown: flag("unknown")?,
            items: array(&q["items"])?,
            cones: array(&q["cones"])?,
            cancel,
        };
        if stock.items.len() > 5000 || stock.cones.len() > 5000 {
            return Err(Invalid("库存超出上限"));
        }
        for x in stock.items.iter().chain(stock.cones) {
            if !x.is_object()
                || ["conflict", "unidentified_owner"]
                    .iter()
                    .any(|k| x.get(k).is_some_and(|v| !v.is_boolean()))
            {
                return Err(Invalid("库存归属格式错误"));
            }
        }
        let cards = stock.cards(q["countBy"] == "copy")?;
        let min = cost + cards.first_key_value().ok_or(Unsupported)?.0;
        if min > cap {
            return Err(Message(format!("完整同命途配装至少需要 {min} 金")));
        }
        let plans = stock.outfits()?;
        let mut variants = vec![];
        let mut best = 0;
        let mut highest = f64::NEG_INFINITY;
        for (&price, card) in cards.range(..=cap - cost) {
            let mut options = plans
                .iter()
                .map(|plan| stock.build(cost + price, card, plan))
                .collect::<Result<Vec<_>>>()?;
            let score = |v: &Value| v["score"].as_f64().unwrap();
            options.sort_by(|a, b| score(b).total_cmp(&score(a)));
            let mut v = options.remove(0);
            if score(&v) > highest {
                best = variants.len();
                highest = score(&v);
            }
            v["alternatives"] = Value::Array(options);
            variants.push(v);
        }
        let ids = stock.members.iter().map(|m| &m.unit.id).collect::<Vec<_>>();
        Ok(json!({"variants":variants,"best":best,"ids":ids}))
    }
}
