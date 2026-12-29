//! Immutable single-snapshot six-slot optimization. Trials never mutate the input build.
mod rank;
mod search;
use super::{
    build::{compile, key, list},
    inventory::{baseline, normalize_cone},
    scoring::Scorer,
};
use crate::classic::{fsum, objectives, Scenario};
use search::Piece;
use serde_json::{json, Value};
use star_domain::equipment::{BuildSource, Modifiers, Slot, Stat};
use std::collections::BTreeMap;
const EPS: f64 = 1e-9;
const LABELS: [&str; 6] = ["头部", "手部", "躯干", "脚部", "位面球", "连结绳"];
type Reply<T> = Result<T, String>;
type Required = BTreeMap<usize, usize>;
type Bonuses = BTreeMap<usize, Vec<[f64; 3]>>;
struct Card {
    item: Value,
    score: f64,
}
struct Search<'a> {
    db: &'a dyn BuildSource,
    q: &'a Value,
    items: &'a [Value],
    build: Value,
    id: String,
    scorer: Scorer<'a>,
    mode: &'a str,
    seed: Option<u64>,
    runs: u64,
    top: usize,
    width: usize,
    borrow: bool,
    speed: f64,
    crit: f64,
    required: Required,
    cards: BTreeMap<usize, Card>,
    variants: Vec<([f64; 3], Vec<usize>)>,
    base_score: f64,
}
fn int(q: &Value, k: &str, default: u64, low: u64, high: u64) -> Reply<u64> {
    q.get(k)
        .map_or(Some(default), Value::as_u64)
        .filter(|v| (low..=high).contains(v))
        .ok_or_else(|| format!("{k}: expected integer in [{low}, {high}]"))
}
fn number(q: &Value, k: &str, max: f64) -> Reply<f64> {
    q.get(k)
        .map_or(Some(0.), Value::as_f64)
        .filter(|v| (0.0..=max).contains(v))
        .ok_or_else(|| format!("{k} 必须在 0 到 {max} 之间"))
}
fn stat(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_default()
}
fn owned(v: &Value, id: &str) -> bool {
    v["owner"].is_null() || v["owner"] == "" || v["owner"] == id
}
fn eligible(v: &Value, id: &str, borrow: bool) -> bool {
    borrow || (owned(v, id) && v["conflict"] != true && v["unidentified_owner"] != true)
}
fn cancel(stop: &dyn Fn() -> bool) -> Reply<()> {
    if stop() {
        Err("配装搜索已取消或超时".into())
    } else {
        Ok(())
    }
}
impl<'a> Search<'a> {
    fn new(
        db: &'a dyn BuildSource,
        q: &'a Value,
        stop: &dyn Fn() -> bool,
        guide: Option<Scorer<'a>>,
    ) -> Reply<Self> {
        let items = q["items"]
            .as_array()
            .filter(|v| (1..=5000).contains(&v.len()))
            .ok_or("请先导入 1–5000 件遗器")?;
        let id = key(&q["build"]["id"]).map_err(|_| "未知角色")?;
        let mut build = baseline(db, &id).map_err(|_| "角色行迹无效")?;
        build["cone"] = q["build"]["cone"].clone();
        list(&q["build"], "relics").map_err(|_| "数据应为数组")?;
        let scorer = match guide {
            Some(s) => s,
            None => Scorer::new(db, &id, &q["weights"])?,
        };
        let mode = q
            .get("objective")
            .map_or(Some("score"), Value::as_str)
            .filter(|x| objectives(&id).contains(x))
            .ok_or("该角色或目标不支持战斗复算")?;
        let runs = int(q, "runs", 8, 1, 32)?;
        let top = int(q, "top", 24, 1, 64)? as usize;
        let width = int(q, "width", 14, 6, 18)? as usize;
        let speed = number(q, "speed", 1000.)?;
        let crit = number(q, "crit", 100.)? / 100.;
        let borrow = q
            .get("borrow")
            .map_or(Some(false), Value::as_bool)
            .ok_or("约束格式错误")?;
        if let Some(m) = q.get("mains") {
            for s in m.as_object().ok_or("约束格式错误")?.keys() {
                serde_json::from_value::<Slot>(json!(s)).map_err(|_| "未知的主词条部位")?;
            }
        }
        let mut required = Required::new();
        if let Some(map) = q.get("sets") {
            for (s, n) in map.as_object().ok_or("约束格式错误")? {
                if !db.tables().sets.contains_key(s) || !matches!(n.as_u64(), Some(2 | 4)) {
                    return Err("套装约束仅支持已知套装的 2 件或 4 件".into());
                }
                required.insert(
                    s.parse().map_err(|_| "套装 ID 无效")?,
                    n.as_u64().unwrap() as usize,
                );
            }
        }
        for (planar, cap) in [(false, 4), (true, 2)] {
            if required
                .iter()
                .filter(|(s, _)| (**s >= 300) == planar)
                .map(|(_, n)| n)
                .sum::<usize>()
                > cap
            {
                return Err("套装需求超过部位上限".into());
            }
        }
        let base = compile(db, &build).map_err(|_| "当前光锥无效")?.stats;
        let mut s = Self {
            db,
            q,
            items,
            build,
            id,
            scorer,
            mode,
            seed: None,
            runs,
            top,
            width,
            borrow,
            speed,
            crit,
            required,
            cards: BTreeMap::new(),
            variants: vec![],
            base_score: 0.,
        };
        if let Some(entries) = q.get("cones") {
            let entries = entries.as_array().ok_or("数据应为数组")?;
            if entries.len() > 5000 {
                return Err("最多导入 5000 张光锥".into());
            }
            let mut unit = s.build.clone();
            unit["cone"] = Value::Null;
            let bare = compile(db, &unit).map_err(|_| "角色面板无效")?.stats;
            s.base_score = s.scorer.cone_value(&bare, &base);
            let path = db.definition(&s.id).ok_or("未知角色")?.path;
            let mut seen = BTreeMap::new();
            let mut cards = vec![];
            for (i, e) in entries.iter().enumerate() {
                if !eligible(e, &s.id, borrow) {
                    continue;
                }
                let item = normalize_cone(db.tables(), &e["item"]).map_err(|_| "光锥无效")?;
                if !s.scorer.recommended(&item) {
                    continue;
                }
                if db
                    .tables()
                    .light_cones
                    .get(item["id"].as_str().unwrap())
                    .is_none_or(|d| d.path != path)
                {
                    continue;
                }
                let priority = (
                    e["conflict"] == true,
                    e["unidentified_owner"] == true || !owned(e, &s.id),
                    e["owner"] != s.id,
                    i,
                );
                let pos = *seen.entry(item.to_string()).or_insert(cards.len());
                if pos == cards.len() {
                    cards.push((priority, item));
                } else if priority < cards[pos].0 {
                    cards[pos] = (priority, item);
                }
            }
            if cards.is_empty() {
                return Err("没有可用的同命途光锥，请检查库存、归属或改为固定光锥。".into());
            }
            for ((_, _, _, i), item) in cards {
                cancel(stop)?;
                unit["cone"] = item.clone();
                let p = compile(db, &unit).map_err(|_| "光锥面板无效")?.stats;
                let threshold = [p.base_spd, speed - p.spd, crit - p.crit_rate];
                if let Some((_, ids)) = s.variants.iter_mut().find(|(a, _)| *a == threshold) {
                    ids.push(i);
                } else {
                    s.variants.push((threshold, vec![i]));
                }
                s.cards.insert(
                    i,
                    Card {
                        item,
                        score: s.scorer.cone_value(&bare, &p),
                    },
                );
            }
        } else {
            s.variants.push((
                [base.base_spd, speed - base.spd, crit - base.crit_rate],
                vec![],
            ));
        }
        if mode != "score" {
            let scene = Scenario::parse(db, &q["scenario"])?;
            scene.check_viewer(runs)?;
            s.seed = Some(scene.seed);
            if q["scenario"]["av"].as_f64().unwrap_or(550.) * top as f64 * runs as f64 > 800000. {
                return Err("复算量过大，请降低候选数、种子数或行动值".into());
            }
            if !q["scenario"]["team"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| key(&m["id"]).ok().as_ref() == Some(&s.id))
            {
                return Err("复算队伍缺少当前角色或角色重复".into());
            }
        }
        Ok(s)
    }
    fn bonuses(&self, speed: f64) -> Bonuses {
        self.db
            .tables()
            .sets
            .iter()
            .filter_map(|(id, set)| {
                let tiers = set
                    .properties
                    .iter()
                    .map(|tier| {
                        let mut m = Modifiers::default();
                        m.apply(tier);
                        [
                            fsum(m.entries().map(|(k, x)| self.scorer.set_value(k, x, speed))),
                            speed * m.get(Stat::SpeedAddedRatio),
                            m.get(Stat::CriticalChanceBase),
                        ]
                    })
                    .collect();
                Some((id.parse().ok()?, tiers))
            })
            .collect()
    }
    fn allowed_main(&self, p: &Value) -> bool {
        if !self.scorer.priorities.is_empty() {
            let Ok((slot, main)) = serde_json::from_value(json!([p["slot"], p["main"]])) else {
                return false;
            };
            if !self.scorer.allows(slot, main) {
                return false;
            }
        }
        self.q["mains"]
            .get(p["slot"].as_str().unwrap())
            .is_none_or(|v| v == &p["main"])
    }
    fn groups(&self, stop: &dyn Fn() -> bool) -> Reply<[Vec<Piece>; 6]> {
        let mut groups: [Vec<Piece>; 6] = std::array::from_fn(|_| vec![]);
        for (index, entry) in self.items.iter().enumerate() {
            if index % 64 == 0 {
                cancel(stop)?;
            }
            if !eligible(entry, &self.id, self.borrow) {
                continue;
            }
            let p = self
                .scorer
                .piece(&entry["item"], false)
                .map_err(|_| "遗器词条无效")?;
            if !self.allowed_main(&p) {
                continue;
            }
            let slot =
                serde_json::from_value::<Slot>(p["slot"].clone()).map_err(|_| "部位无效")? as usize;
            let sid = p["set"]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or("套装无效")?;
            if !self.required.contains_key(&sid)
                && self
                    .required
                    .iter()
                    .filter(|(k, _)| (**k >= 300) == (sid >= 300))
                    .map(|(_, n)| n)
                    .sum::<usize>()
                    == if slot < 4 { 4 } else { 2 }
            {
                continue;
            }
            groups[slot].push(Piece {
                index,
                sid,
                score: stat(&p, "score"),
                speed: stat(&p, "speed"),
                crit: stat(&p, "crit"),
            });
        }
        let missing: Vec<_> = LABELS
            .into_iter()
            .zip(&groups)
            .filter_map(|(k, g)| g.is_empty().then_some(k))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "缺少符合条件的遗器：{}。请检查主词条、套装或借用范围。",
                missing.join("、")
            ));
        }
        for (&sid, &n) in &self.required {
            if groups
                .iter()
                .filter(|g| g.iter().any(|p| p.sid == sid))
                .count()
                < n
            {
                return Err(format!(
                    "{} 不足 {n} 个不同部位",
                    self.db.tables().sets[&sid.to_string()].name_zh
                ));
            }
        }
        Ok(groups)
    }
}
pub fn optimize(db: &dyn BuildSource, q: &Value, stop: &dyn Fn() -> bool) -> Reply<Value> {
    cancel(stop)?;
    let search = Search::new(db, q, stop, None)?;
    search.rank(stop)
}
pub(crate) fn guided<'a>(
    db: &'a dyn BuildSource,
    q: &'a Value,
    stop: &dyn Fn() -> bool,
    scorer: Scorer<'a>,
) -> Reply<Value> {
    cancel(stop)?;
    Search::new(db, q, stop, Some(scorer))?.rank(stop)
}
