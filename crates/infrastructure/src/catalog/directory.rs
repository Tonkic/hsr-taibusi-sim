use super::*;
use serde_json::json;
use star_domain::equipment::{BuildSource, Profile, Slot, Stat};
use star_domain::Growth;

// Parse only the two numeric sections in the checksum-pinned generated dialect.
pub(super) fn profiles(
    yaml: &str,
    overrides: Option<&Map<String, Value>>,
) -> Result<BTreeMap<String, Profile>> {
    let mut out = BTreeMap::new();
    let mut current = None;
    let mut weights = false;
    let mut slot = None;
    for line in yaml.lines() {
        if line.starts_with("  ") && !line.starts_with("   ") {
            current = None;
            weights = false;
            slot = None;
            if let Some((id, _)) = line[2..]
                .strip_suffix(":fribbels_default:")
                .and_then(|s| s.split_once(':'))
                .filter(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
            {
                current = Some(out.entry(id.to_string()).or_insert_with(|| Profile {
                    source: "Fribbels".into(),
                    ..Default::default()
                }));
            }
            continue;
        }
        let Some(p) = current.as_deref_mut() else {
            continue;
        };
        let Some(row) = line.strip_prefix("      ") else {
            weights = line == "    stat_weights:";
            slot = None;
            continue;
        };
        if weights {
            let (k, v) = row.split_once(": ").ok_or(Error::Definition)?;
            let n = v
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.)
                .ok_or(Error::Definition)?;
            p.weights
                .insert(Stat::scan(k, true).ok_or(Error::Definition)?, n);
        } else if let Some(name) = row.strip_suffix(':') {
            slot = Slot::scan(name);
        } else if let (Some(slot), Some(label)) = (slot, row.strip_prefix("- ")) {
            p.mains
                .entry(slot)
                .or_default()
                .push(Stat::scan(label, true).ok_or(Error::Definition)?);
        }
    }
    if out.values().any(|p| p.weights.len() != 12) {
        return Err(Error::Definition);
    }
    if let Some(rows) = overrides {
        for (k, v) in rows {
            out.insert(k.clone(), serde_json::from_value(v.clone())?);
        }
    }
    Ok(out)
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub(super) fn project(t: &Tables, lock: &Value, version: Option<&str>) -> Result<Value> {
    let mut chars = json!({});
    let skills = &t["character_skills"];
    let revision = lock
        .get("expansion")
        .unwrap_or(&lock["sources"]["starrailres"]["sha"]);
    for (id, c) in &t["characters"] {
        let names = list(&c["skills"])
            .iter()
            .map(|s| {
                skills
                    .get(s.as_str().ok_or(Error::Definition)?)
                    .map(|x| x["name"].clone())
                    .ok_or(Error::Definition)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut traces = vec![];
        let mut ranks = vec![];
        for key in list(&c["skill_trees"])
            .iter()
            .filter_map(Value::as_str)
            .filter(|k| k.strip_prefix(id).is_some_and(|s| s.len() == 3))
        {
            let row = t["character_skill_trees"]
                .get(key)
                .ok_or(Error::Definition)?;
            let name = row["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    list(&row["level_up_skills"])
                        .iter()
                        .find_map(|x| skills.get(x["id"].as_str()?)?["name"].as_str())
                })
                .unwrap_or("");
            let idx = row["max_level"]
                .as_u64()
                .and_then(|n| n.checked_sub(1))
                .ok_or(Error::Definition)? as usize;
            traces.push(json!({"id":key,"anchor":row["anchor"],"name":name,"level":row["max_level"],"links":row["pre_points"],"properties":row["levels"][idx]["properties"]}));
        }
        for key in list(&c["ranks"])
            .iter()
            .filter_map(Value::as_str)
            .filter(|k| k.strip_prefix(id).is_some_and(|s| s.len() == 2))
        {
            let r = t["character_ranks"].get(key).ok_or(Error::Definition)?;
            let changes: Vec<_> = list(&r["level_up_skills"])
                .iter()
                .filter_map(|x| {
                    let skill = skills.get(x["id"].as_str()?)?;
                    Some(json!({"name":skill["name"],"value":x["num"]}))
                })
                .collect();
            ranks.push(json!({"rank":r["rank"],"name":r["name"],"description":"","skills":changes,"key":key}));
        }
        chars[id] = json!({"name":c["name"],"rarity":c["rarity"],"element":c["element"],"path":c["path"],"tag":c["tag"],"portrait":null,"skills":names,"traces":traces,"eidolons":ranks});
        if let Some(p) = t.get("scoring_profiles").filter(|m| !m.is_empty()) {
            chars[id]["scoring_source"] = p.get(id).unwrap_or(&Value::Null)["source"].clone();
        }
    }
    let mut cones = json!({});
    for (id, c) in &t["light_cones"] {
        let r = t["light_cone_ranks"].get(id).ok_or(Error::Definition)?;
        let mut card = c.clone();
        if !card.is_object() {
            return Err(Error::Definition);
        }
        card["skill"] = r["skill"].clone();
        card["properties"] = r["properties"].clone();
        card["portrait"] = Value::Null;
        card["thumbnail"] = Value::Null;
        cones[id] = card;
    }
    Ok(
        json!({"revision":revision,"scoring_revision":lock["sources"]["fribbels"]["sha"],"version":version.unwrap_or("builtin"),"characters":chars,"cones":cones,"relics":t["relics"],"sets":t["relic_sets"],"mains":t["relic_main_affixes"],"subs":t["relic_sub_affixes"]}),
    )
}
fn hash(v: &Value, len: usize) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == len && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
}
fn cache(root: &Path, revision: &Value, prefix: &str) -> Option<Value> {
    if !hash(revision, 40) {
        return None;
    }
    let path = root
        .join("dossier-cache")
        .join(format!("{prefix}{}.json", revision.as_str()?));
    if fs::metadata(&path).ok()?.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mut data: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (data["schema"] == 1 && data["revision"] == *revision).then(|| data["items"].take())
}
impl Catalog {
    /// Names from the verified display catalog, not from the optional image index.
    pub fn relic_labels(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.directory["relics"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .filter_map(|r| {
                Some((
                    r["set_id"].as_str()?,
                    r["type"].as_str()?,
                    r["name"].as_str()?,
                ))
            })
    }
    pub fn directory(&self, root: &Path) -> Result<Value> {
        let mut out = self.directory.clone();
        let refs = cache(root, &out["revision"], "").unwrap_or_default();
        let cards = cache(root, &out["revision"], "cones-").unwrap_or_default();
        let g = Growth::new(80, None).unwrap();
        for (id, c) in out["cones"].as_object_mut().ok_or(Error::Definition)? {
            let row = self
                .equipment
                .light_cone_promotions
                .get(id)
                .ok_or(Error::Definition)?
                .row(g);
            c["stats"] = json!({"hp":row.hp.at(g),"atk":row.atk.at(g),"def":row.def.at(g)});
            let art = &cards[id];
            if art["name"] == c["name"]
                && hash(&art["sha256"], 64)
                && hash(&art["thumbnail"], 64)
                && art["bytes"].as_u64().is_some_and(|n| n > 0)
            {
                c["portrait"] = art["sha256"].clone();
                c["thumbnail"] = art["thumbnail"].clone();
            }
        }
        for (id, c) in out["characters"].as_object_mut().ok_or(Error::Definition)? {
            let art = &refs[id];
            let effects = &art["effects"];
            let valid = art["name"] == c["name"]
                && hash(&art["sha256"], 64)
                && effects.as_object().is_some_and(|m| m.len() == 6)
                && list(&c["eidolons"]).len() == 6
                && list(&c["eidolons"]).iter().all(|e| {
                    effects[e["key"].as_str().unwrap()]
                        .as_str()
                        .is_some_and(|s| {
                            (1..=4000).contains(&s.trim().chars().count()) && !s.contains('#')
                        })
                });
            if valid {
                c["portrait"] = art["sha256"].clone();
            }
            for e in c["eidolons"].as_array_mut().unwrap() {
                let k = e.as_object_mut().unwrap().remove("key").unwrap();
                if valid {
                    e["description"] = effects[k.as_str().unwrap()].clone();
                }
            }
            let ([basic, skill, ult, talent], _) = self.training(id).ok_or(Error::Definition)?;
            c["baseline"] = json!({"id":id,"training":"max","level":80,"ascension":6,"equipment_mode":"static","levels":{"basic":basic,"skill":skill,"ult":ult,"talent":talent},"relics":[]});
        }
        Ok(out)
    }
}
