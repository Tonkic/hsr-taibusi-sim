//! Weighted five-star midpoint rolls. Forecasts do not feed current scores or constraints.
use super::{build::*, *};
use crate::classic::fsum;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use Stat::*;
type Reply<T> = std::result::Result<T, String>;
fn default_profile(path: Path) -> Profile {
    let mut p = Profile {
        source: "通用 · 命途".into(),
        ..Default::default()
    };
    let (ratio, flat) = match path {
        Path::Knight => (DefenceAddedRatio, DefenceDelta),
        Path::Priest | Path::Shaman => (HPAddedRatio, HPDelta),
        _ => (AttackAddedRatio, AttackDelta),
    };
    p.weights
        .extend([(SpeedDelta, 1.), (ratio, 1.), (flat, 0.5)]);
    if ratio == AttackAddedRatio {
        p.weights.extend([
            (CriticalChanceBase, 1.),
            (CriticalDamageBase, 1.),
            (BreakDamageAddedRatioBase, 0.5),
        ]);
    } else {
        p.weights.insert(StatusResistanceBase, 0.5);
    }
    if path == Path::Warlock {
        p.weights.insert(StatusProbabilityBase, 1.);
    }
    p
}
fn mid(row: &Affix) -> f64 {
    row.base + f64::from(row.step_num.unwrap_or_default()) * row.step / 2.
}
pub struct Scorer<'a> {
    t: &'a EquipmentTables,
    pub profile: Profile,
    element: Stat,
    elation: bool,
    pub weights: BTreeMap<Stat, f64>,
    units: BTreeMap<Stat, f64>,
    mains: BTreeMap<Stat, f64>,
    pub(crate) priorities: BTreeMap<(Slot, Stat), usize>,
    pub(crate) cards: Vec<(String, Option<u64>)>,
}
impl<'a> Scorer<'a> {
    pub fn new(db: &'a dyn BuildSource, id: &str, overrides: &Value) -> Reply<Self> {
        let c = db.definition(id).ok_or("未知角色")?;
        let t = db.tables();
        let profile = db
            .profile(id)
            .cloned()
            .unwrap_or_else(|| default_profile(c.path));
        let mut weights = BTreeMap::new();
        let mut units = BTreeMap::new();
        let mut mains = BTreeMap::new();
        for row in t
            .relic_sub_affixes
            .get("5")
            .ok_or("缺少五星副词条")?
            .affixes
            .values()
        {
            if mid(row) <= 0. {
                return Err("副词条基准无效".into());
            }
            units.insert(row.property, mid(row));
            weights.insert(
                row.property,
                profile
                    .weights
                    .get(&row.property)
                    .copied()
                    .unwrap_or_default(),
            );
        }
        if !overrides.is_null() {
            for (k, x) in overrides.as_object().ok_or("未知的副词条权重")? {
                let stat: Stat =
                    serde_json::from_value(json!(k)).map_err(|_| "未知的副词条权重")?;
                *weights.get_mut(&stat).ok_or("未知的副词条权重")? = x
                    .as_f64()
                    .filter(|n| (0.0..=2.).contains(n))
                    .ok_or("副词条权重应在 0 到 2 之间")?;
            }
        }
        for group in ["51", "52", "53", "54", "55", "56"] {
            for row in t
                .relic_main_affixes
                .get(group)
                .ok_or("缺少五星主词条")?
                .affixes
                .values()
            {
                mains.insert(row.property, row.base + 15. * row.step);
            }
        }
        Ok(Self {
            t,
            profile,
            weights,
            units,
            mains,
            priorities: BTreeMap::new(),
            cards: vec![],
            element: c.element.bonus(),
            elation: c.path == Path::Elation,
        })
    }
    pub(crate) fn recommended(&self, item: &Value) -> bool {
        self.cards.is_empty()
            || self
                .cards
                .iter()
                .any(|(id, rank)| item["id"] == *id && rank.is_none_or(|r| item["rank"] == r))
    }
    pub(crate) fn allows(&self, slot: Slot, main: Stat) -> bool {
        self.priorities.is_empty()
            || matches!(slot, Slot::Head | Slot::Hand)
            || self.priorities.contains_key(&(slot, main))
    }
    fn preferred(&self, slot: Slot) -> &[Stat] {
        self.profile.mains.get(&slot).map_or(&[], Vec::as_slice)
    }
    pub fn set_value(&self, mut k: Stat, mut x: f64, speed: f64) -> f64 {
        if k == SpeedAddedRatio {
            k = SpeedDelta;
            x *= speed;
        }
        if let Some(unit) = self.units.get(&k) {
            return x * self.weights[&k] / unit;
        }
        if k == self.element
            || k == SPRatioBase
            || (k == HealRatioBase && self.preferred(Slot::Body).contains(&k))
            || (k == ElationDamageAddedRatioBase && self.elation)
        {
            return x * 6. / self.mains.get(&k).unwrap_or(&0.3888);
        }
        0.
    }
    pub fn cone_value(&self, bare: &Panel, equipped: &Panel) -> f64 {
        let stats = [
            (HPDelta, equipped.hp - bare.hp),
            (AttackDelta, equipped.atk - bare.atk),
            (DefenceDelta, equipped.def - bare.def),
            (SpeedDelta, equipped.spd - bare.spd),
            (CriticalChanceBase, equipped.crit_rate - bare.crit_rate),
            (CriticalDamageBase, equipped.crit_dmg - bare.crit_dmg),
        ];
        let extra = [
            SPRatioBase,
            HealRatioBase,
            BreakDamageAddedRatioBase,
            StatusProbabilityBase,
            StatusResistanceBase,
            ElationDamageAddedRatioBase,
            self.element,
            AllDamageTypeAddedRatio,
        ];
        fsum(
            stats
                .into_iter()
                .chain(extra.into_iter().map(|k| {
                    (
                        if k == AllDamageTypeAddedRatio {
                            self.element
                        } else {
                            k
                        },
                        equipped.mods.get(k) - bare.mods.get(k),
                    )
                }))
                .map(|(k, x)| self.set_value(k, x, bare.spd)),
        )
    }
    pub fn piece(&self, item: &Value, forecast: bool) -> Result<Value> {
        let t = self.t;
        let mods = affixes(t, std::slice::from_ref(item), true)?.mods;
        let meta = &t.relics[&key(&item["id"])?];
        let slot = meta.slot;
        let level = integer(item, "level", 0)?;
        let main = &t.relic_main_affixes[&meta.main_affix_id].affixes[&key(&item["main"])?];
        let stat = main.property;
        let preferred = self.preferred(slot);
        let affinity = if !self.priorities.is_empty() && !matches!(slot, Slot::Head | Slot::Hand) {
            self.priorities
                .get(&(slot, stat))
                .map_or(0., |tier| 1. / (1. + *tier as f64))
        } else if matches!(slot, Slot::Head | Slot::Hand) || preferred.contains(&stat) {
            1.
        } else if stat == self.element || matches!(stat, SPRatioBase | HealRatioBase) {
            if preferred.is_empty() {
                1.
            } else {
                0.5
            }
        } else {
            self.weights.get(&stat).copied().unwrap_or_default().min(1.)
                * if preferred.is_empty() { 1. } else { 0.6 }
        };
        let rate = 6. * affinity / self.mains.get(&stat).ok_or(Invalid::Definition)?;
        let main_score = rate * mods.get(stat);
        let pool = &t.relic_sub_affixes[&meta.sub_affix_id].affixes;
        let mut gains = BTreeMap::new();
        for r in pool.values() {
            let k = r.property;
            let w = self.weights.get(&k).ok_or(Invalid::Definition)?;
            gains.insert(k, w * mid(r) / self.units[&k]);
        }
        let mut subs = vec![];
        let mut scores = vec![];
        let mut existing = vec![];
        let mut useful = 0;
        for entry in list(item, "subs")? {
            let k = pool[&key(&entry["id"])?].property;
            let w = self.weights[&k];
            let x = mods.get(k);
            let rolls = x / self.units[&k];
            let score = w * rolls;
            let gain = gains[&k];
            useful += usize::from(w > 0.);
            scores.push(score);
            existing.push(gain);
            if forecast {
                subs.push(json!({"stat":k,"value":x,"weight":w,"score":score,"count":entry["count"],"rolls":rolls,"gain":gain}));
            }
        }
        let sub_score = fsum(scores.into_iter());
        let mut out = json!({"main":stat,"score":main_score+sub_score,"slot":slot,"set":meta.set_id,"speed":mods.get(SpeedDelta),"crit":mods.get(CriticalChanceBase)});
        if !forecast {
            return Ok(out);
        }
        for (k, _) in mods.entries() {
            gains.remove(&k);
        }
        let max = meta.max_level;
        let next = (3 * (level / 3 + 1)).min(max);
        let steps = usize::from(max / 3 - level / 3);
        let missing = steps.min(4 - subs.len());
        let mut known = vec![];
        let mut later = vec![];
        for (k, x) in preview(t, item, &mods)? {
            later.push(gains.remove(&k).ok_or(Invalid::Affix)?);
            known.push(x * self.weights[&k] / self.units[&k]);
        }
        let mean = fsum(gains.values().copied()) / gains.len().max(1) as f64;
        let unknown = (missing - known.len()) as f64;
        let upgrade = (fsum(existing.into_iter()) + fsum(later.into_iter()) + mean * unknown) / 4.;
        let future = sub_score
            + fsum(known.iter().copied())
            + unknown * mean
            + (steps - missing) as f64 * upgrade;
        let full = main_score + f64::from(max - level) * main.step * rate + future;
        let gain = if steps == 0 {
            0.
        } else {
            f64::from(next - level) * main.step * rate
                + known
                    .first()
                    .copied()
                    .unwrap_or(if missing > 0 { mean } else { upgrade })
        };
        let extra = json!({"main_score":main_score,"sub_score":sub_score,"useful":useful,"subs":subs,"next_level":next,"full_score":full,"preview_count":known.len(),"next_gain":gain,"capped":level==max});
        out.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        Ok(out)
    }
}
pub fn scores(db: &dyn BuildSource, q: &Value) -> Reply<Value> {
    let id = key(&q["id"]).map_err(|_| "未知角色")?;
    let scorer = Scorer::new(db, &id, &q["weights"])?;
    score_items(&scorer, q)
}
pub(crate) fn score_items(scorer: &Scorer<'_>, q: &Value) -> Reply<Value> {
    let items = list(q, "items").map_err(|_| "数据应为数组")?;
    if items.len() > 5000 {
        return Err("最多评分 5000 件遗器".into());
    }
    let mut pieces = vec![];
    for item in items {
        let mut v = scorer
            .piece(item, true)
            .map_err(|e| format!("遗器词条或预览无效：{e:?}"))?;
        if q["compact"] == true {
            v.as_object_mut().unwrap().retain(|k, _| {
                matches!(
                    k.as_str(),
                    "score" | "useful" | "next_gain" | "next_level" | "capped"
                )
            });
        }
        pieces.push(v);
    }
    Ok(json!({"weights":scorer.weights,"source":scorer.profile.source,"pieces":pieces}))
}
