//! On-demand display projection. Never reinterpret guide text as combat rules.
use crate::catalog::{Catalog, Error};
use serde_json::{json, Map, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, Error>;
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn entries(v: &Value) -> Result<Vec<(&String, &Value)>> {
    let mut rows: Vec<_> = v.as_object().ok_or(Error::Definition)?.iter().collect();
    // JS enumerates integer keys numerically, not lexicographically.
    rows.sort_by_key(|(k, _)| k.parse::<u64>().unwrap_or(u64::MAX));
    Ok(rows)
}
fn params(v: &Value, limit: usize) -> Vec<Value> {
    list(v)
        .iter()
        .take(limit)
        .map(|r| {
            if r.as_array().is_some_and(|a| a.iter().all(Value::is_number)) {
                r.clone()
            } else {
                json!([])
            }
        })
        .collect()
}
fn groups(table: &Value) -> Result<Value> {
    let mut result = json!({});
    for (id, group) in entries(table)? {
        let mut rows = vec![];
        for (_, a) in entries(&group["affixes"])? {
            let key = a["affix_id"]
                .as_str()
                .and_then(|k| k.parse::<u32>().ok())
                .ok_or(Error::Definition)?;
            rows.push(json!({"id":key,"property":a["property"],"base":a["base"],"step":a["step"]}));
        }
        result[id] = rows.into();
    }
    Ok(result)
}
fn base(row: &Value, character: bool) -> Value {
    let stats = &row["values"][0];
    let mut out =
        json!({"hp":stats["hp"]["base"],"atk":stats["atk"]["base"],"def":stats["def"]["base"]});
    if character {
        for k in ["spd", "crit_rate", "crit_dmg"] {
            out[k] = stats[k]["base"].clone();
        }
    }
    out
}
fn trace(data: &Value, key: &str) -> Result<Value> {
    let t = &data["character_skill_trees"][key];
    let level = t["max_level"].as_u64().ok_or(Error::Definition)? as usize;
    let point = t["anchor"]
        .as_str()
        .and_then(|s| s.strip_prefix("Point"))
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or(Error::Definition)?;
    let mut skills = vec![];
    for link in list(&t["level_up_skills"]) {
        let id = link["id"].as_str().ok_or(Error::Definition)?;
        let row = &data["character_skills"][id];
        if !row.is_object() {
            continue;
        }
        let text = |k: &str| row[k].as_str().unwrap_or_default();
        skills.push(json!({"id":id,"name":text("name"),"kind":text("type_text"),"effect":text("effect_text"),"element":text("element"),"params":params(&row["params"],level)}));
    }
    let first = skills.first().unwrap_or(&Value::Null);
    let name = t["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| first["name"].as_str().filter(|s| !s.is_empty()))
        .unwrap_or("行迹");
    let levels = list(&t["levels"]);
    let req: Vec<_> = levels
        .iter()
        .map(|row| {
            let mut result = Map::new();
            for k in ["level", "promotion"] {
                if let Some(n) = row.get(k) {
                    result.insert(k.to_owned(), n.clone());
                }
            }
            result
        })
        .collect();
    let props = &levels.last().ok_or(Error::Definition)?["properties"];
    Ok(
        json!({"id":key,"point":point,"name":name,"kind":first["kind"].as_str().unwrap_or_default(),"effect":first["effect"].as_str().unwrap_or_default(),"level":level,"links":t["pre_points"],"props":props,"params":params(&t["params"],level),"requirements":req,"skills":skills}),
    )
}
fn own<'a>(keys: &'a Value, id: &'a str, suffix: usize) -> impl Iterator<Item = &'a str> {
    list(keys)
        .iter()
        .filter_map(Value::as_str)
        .filter(move |k| k.strip_prefix(id).is_some_and(|s| s.len() == suffix))
}
impl Catalog {
    /// Load only the verified tables of this snapshot. Optional pictures and descriptions
    /// are overlaid by the resource adapter, never by the calculation catalog.
    pub fn library(&self, root: &Path) -> Result<Value> {
        let dir = if self.manifest()["schema"] == 2 {
            root.join("releases").join(self.fingerprint())
        } else {
            root.to_owned()
        };
        let data = self.raw(&dir)?;
        let mut characters = vec![];
        for (id, c) in entries(&data["characters"])? {
            let name = match c["name"].as_str().ok_or(Error::Definition)? {
                "{NICKNAME}"
                    if c["tag"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("playerboy")) =>
                {
                    "开拓者 · 穹"
                }
                "{NICKNAME}" => "开拓者 · 星",
                name => name,
            };
            let traces = own(&c["skill_trees"], id, 3)
                .map(|key| trace(&data, key))
                .collect::<Result<Vec<_>>>()?;
            let souls: Vec<_> = own(&c["ranks"], id, 2)
                .map(|key| {
                    let r = &data["character_ranks"][key];
                    json!({"name":r["name"],"rank":r["rank"],"description":""})
                })
                .collect();
            characters.push(json!({"id":id,"name":name,"path":c["path"],"rarity":c["rarity"],"element":c["element"],"base":base(&data["character_promotions"][id],true),"traces":traces,"souls":souls}));
        }
        let mut cones = vec![];
        for (id, c) in entries(&data["light_cones"])? {
            let r = &data["light_cone_ranks"][id];
            cones.push(json!({"id":id,"name":c["name"],"path":c["path"],"rarity":c["rarity"],"skill":r["skill"],"ranks":r["properties"],"base":base(&data["light_cone_promotions"][id],false)}));
        }
        let main = groups(&data["relic_main_affixes"])?;
        let sub = groups(&data["relic_sub_affixes"])?;
        let mut pieces = std::collections::BTreeMap::<&str, Vec<Value>>::new();
        for (id, p) in entries(&data["relics"])? {
            let key = |k: &str| p[k].as_str().ok_or(Error::Definition);
            let m = key("main_affix_id")?;
            let s = key("sub_affix_id")?;
            if !main[m].is_array() || !sub[s].is_array() {
                return Err(Error::Definition);
            }
            pieces.entry(key("set_id")?).or_default().push(json!({"id":id,"name":p["name"],"slot":p["type"],"rarity":p["rarity"],"mainGroup":m,"subGroup":s,"maxLevel":p["max_level"]}));
        }
        let mut sets = vec![];
        for (id, s) in entries(&data["sets"])? {
            let bonuses = &s["properties"];
            let raw = Value::Array(
                ["2", "4"]
                    .iter()
                    .map(|&k| s["nanoka_effects"][k]["parameters"].clone())
                    .collect(),
            );
            sets.push(json!({"id":id,"name":s["name_zh"],"kind":s["kind"],"bonuses":bonuses,"params":params(&raw,list(bonuses).len()),"pieces":pieces.remove(id.as_str()).unwrap_or_default()}));
        }
        if !pieces.is_empty() {
            return Err(Error::Definition);
        }
        Ok(
            json!({"release":self.fingerprint(),"characters":characters,"cones":cones,"sets":sets,"mainAffixes":main,"subAffixes":sub}),
        )
    }
}
