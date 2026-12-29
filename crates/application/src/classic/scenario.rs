use super::*;
use crate::equipment::build::{self, Build};
use star_domain::Element;

pub(super) const ACTIONS: [&str; 3] = ["basic", "skill", "ult"];
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kit {
    Hunter,
    Medic,
}
pub(super) struct Member {
    pub id: String,
    pub kit: Kit,
    pub build: Build,
    pub energy: f64,
    pub cap: f64,
    pub element: Element,
    pub weak: bool,
    pub res: f64,
    pub rotation: Vec<usize>,
    pub params: [Vec<f64>; 4],
    pub hits: [Vec<(f64, f64)>; 3],
}
pub(super) struct Enemy {
    pub hp: f64,
    pub toughness: f64,
    pub spd: f64,
    pub level: f64,
    pub attack: f64,
    pub effect_res: f64,
    pub hit_energy: f64,
    pub elite: bool,
}
pub struct Scenario {
    pub seed: u64,
    pub(super) limit: f64,
    pub(super) sp: u8,
    pub(super) heal_at: f64,
    pub(super) team: Vec<Member>,
    pub(super) enemy: Enemy,
}
fn int(v: &Value, key: &str, default: u64, min: u64, max: u64) -> Result<u64> {
    v.get(key)
        .map_or(Some(default), Value::as_u64)
        .filter(|i| (min..=max).contains(i))
        .ok_or_else(|| format!("{key}: expected integer in [{min}, {max}]"))
}
fn number(v: &Value, k: &str, default: f64, low: f64, high: f64) -> Result<f64> {
    v.get(k)
        .map_or(Some(default), Value::as_f64)
        .filter(|n| (low..=high).contains(n))
        .ok_or_else(|| format!("{k}: expected number in [{low}, {high}]"))
}
fn element(s: &str) -> Result<Element> {
    serde_json::from_value(json!(s)).map_err(|_| "Unknown element".into())
}
fn plans(spec: &Value, kit: Kit) -> Result<[Vec<(f64, f64)>; 3]> {
    let mut plans = [10., 20., 30.].map(|n| vec![(1., n)]);
    if let Some(v) = spec.get("hits") {
        for (action, rows) in v.as_object().ok_or("hits must be an object")? {
            let idx = ACTIONS
                .iter()
                .position(|s| s == action)
                .filter(|&i| kit == Kit::Hunter || i == 0)
                .ok_or_else(|| format!("hits.{action}: not a damaging action for this actor"))?;
            let budget = 10 * (idx + 1) as u64;
            let rows = rows
                .as_array()
                .filter(|r| (1..=32).contains(&r.len()))
                .ok_or("hits: expected 1 to 32 hits")?;
            let mut total = 0;
            let mut points = 0;
            let mut plan = vec![];
            for (i, r) in rows.iter().enumerate() {
                if r.as_object()
                    .is_none_or(|m| m.len() != 2 || !m.contains_key("toughness"))
                {
                    return Err("hits: expected weight and toughness".into());
                }
                let err = |s: String| format!("hits.{action}[{i}]: {s}");
                let weight = int(r, "weight", 0, 1, 10000).map_err(err)?;
                let t = int(r, "toughness", 0, 0, budget).map_err(err)?;
                total += weight;
                points += t;
                plan.push((weight as f64, t as f64));
            }
            if points != budget {
                return Err(format!("hits.{action}: total toughness must be {budget}"));
            }
            for (w, _) in &mut plan {
                *w /= total as f64;
            }
            plans[idx] = plan;
        }
    }
    Ok(plans)
}
impl Scenario {
    pub fn parse(db: &dyn BuildSource, q: &Value) -> Result<Self> {
        if !q.is_object() || q.get("scenario").is_some() {
            return Err("Expected a scenario object; use verify for saved replays".into());
        }
        let seed = int(q, "seed", 0, 0, i64::MAX as u64)?;
        let limit = number(q, "av", 550., 0., 100000.)?;
        let mut sp = int(q, "sp", 3, 0, 5)? as u8;
        let heal_at = number(q, "heal_at", 0.65, 0., 1.)?;
        let e = &q["enemy"];
        let mut weak = vec![];
        for x in e["weakness"]
            .as_array()
            .ok_or("Expected enemy.weakness as a list of elements")?
        {
            let w = element(x.as_str().ok_or("Invalid weakness")?)?;
            if weak.contains(&w) {
                return Err("Repeated weakness".into());
            }
            weak.push(w);
        }
        if let Some(res) = e.get("res") {
            for key in res.as_object().ok_or("Invalid enemy.res")?.keys() {
                element(key)?;
                number(res, key, 0., -1., 0.9)?;
            }
        }
        let enemy = Enemy {
            hp: number(e, "hp", 0., 1., 1e12)?,
            toughness: number(e, "toughness", 0., 1., 10000.)?,
            spd: number(e, "spd", 0., 1., 1000.)?,
            level: int(e, "level", 0, 1, 200)? as f64,
            attack: number(e, "attack", -1., 0., 1e9)?,
            effect_res: number(e, "effect_res", 0., 0., 1.)?,
            hit_energy: number(e, "hit_energy", 10., 0., 100.)?,
            elite: e
                .get("elite")
                .map_or(Some(false), Value::as_bool)
                .ok_or("Expected boolean enemy.elite")?,
        };
        let mut team = vec![];
        for spec in q["team"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("Expected a nonempty team list with character IDs")?
        {
            let id = build::key(&spec["id"]).map_err(|_| "Invalid character ID")?;
            if team.iter().any(|m: &Member| m.id == id) {
                return Err("Duplicate team member".into());
            }
            let kit = match id.as_str() {
                "1002" => Kit::Hunter,
                "1105" => Kit::Medic,
                _ => return Err(format!("Character {id}: panel only, no kit")),
            };
            let build = build::compile(db, spec).map_err(|e| format!("Invalid build: {e:?}"))?;
            if build.view["level"] != 80 {
                return Err("Break scaling currently calibrated only for level 80".into());
            }
            let cap = build.view["energy_cap"]
                .as_u64()
                .ok_or("Invalid energy cap")?;
            let energy = int(spec, "energy", 0, 0, cap)? as f64;
            sp = (sp + build.initial_sp).min(5);
            let levels = if spec["training"] == "max" {
                &build.view["training"]["levels"]
            } else {
                &spec["levels"]
            };
            if spec.get("levels").is_some() && !levels.is_object() {
                return Err("Expected levels object".into());
            }
            let mut params = std::array::from_fn(|_| Vec::new());
            for (i, name) in ["basic", "skill", "ult", "talent"].iter().enumerate() {
                let level = int(levels, name, if i == 0 { 6 } else { 10 }, 1, 255)?;
                let min = if kit == Kit::Hunter {
                    [1, 4, 2, 2]
                } else {
                    [1, 5, 2, 2]
                };
                params[i] = db
                    .params(&id, i + 1, level as u8)
                    .filter(|p| p.len() >= min[i])
                    .ok_or("Invalid skill level or params")?
                    .to_vec();
            }
            let mut rotation = vec![1];
            if let Some(r) = spec.get("rotation") {
                rotation = r
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or("Expected a nonempty rotation")?
                    .iter()
                    .map(|a| match a.as_str() {
                        Some("basic") => Ok(0),
                        Some("skill") => Ok(1),
                        _ => Err("Expected basic/skill"),
                    })
                    .collect::<std::result::Result<_, _>>()?;
            }
            let hits = plans(spec, kit)?;
            let element = db.definition(&id).ok_or("Missing definition")?.element;
            let weak = weak.contains(&element);
            let res = number(
                &e["res"],
                &format!("{element:?}"),
                if weak { 0. } else { 0.2 },
                -1.,
                0.9,
            )?;
            team.push(Member {
                id,
                kit,
                build,
                energy,
                cap: cap as f64,
                element,
                weak,
                res,
                rotation,
                params,
                hits,
            });
        }
        Ok(Self {
            seed,
            limit,
            sp,
            heal_at,
            team,
            enemy,
        })
    }
    pub fn check_viewer(&self, runs: u64) -> Result<()> {
        if self.limit > 3000. {
            return Err("Viewer supports up to 3000 AV. Use the CLI for longer runs.".into());
        }
        if !(1..=10000).contains(&runs) || self.seed > (1 << 53) - runs {
            return Err("Invalid viewer seed or run count".into());
        }
        Ok(())
    }
}
