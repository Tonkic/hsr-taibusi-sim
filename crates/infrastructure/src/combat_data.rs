//! Versioned numerical reference. A skill row is not an executable action.
use crate::catalog::{Catalog, Error};
use serde_json::{json, Value};
use star_domain::Eidolon;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type Result<T> = std::result::Result<T, Error>;
fn array(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or(Error::Definition)
}
fn id(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(Error::Definition)
}
fn ids(v: &Value) -> Result<BTreeSet<&str>> {
    array(v)?.iter().map(id).collect()
}
fn row<'a>(table: &'a Value, key: &str) -> Result<&'a Value> {
    table
        .get(key)
        .filter(|v| v["id"] == key)
        .ok_or(Error::Definition)
}
fn select(v: &Value, keys: &[&str]) -> Value {
    let mut out = json!({});
    for &k in keys {
        if let Some(x) = v.get(k) {
            out[k] = x.clone();
        }
    }
    out
}
// Memosprite skills can be shared. Use the owning trace rather than a skill
// prefix, and never sum two alternative trees.
#[derive(Default)]
struct Form<'a> {
    anchors: BTreeMap<&'a str, &'a str>,
    skills: BTreeSet<&'a str>,
    ranks: BTreeMap<u64, &'a str>,
    modifiers: BTreeMap<&'a str, f64>,
}
impl<'a> Form<'a> {
    fn add_trace(&mut self, key: &'a str, t: &'a Value) -> Result<()> {
        let anchor = t["anchor"].as_str().ok_or(Error::Definition)?;
        let levels = array(&t["levels"])?;
        if self.anchors.insert(anchor, key).is_some() || t["max_level"] != levels.len() {
            return Err(Error::Definition);
        }
        let last = levels.last().ok_or(Error::Definition)?;
        for p in array(&last["properties"])? {
            let stat = p["type"].as_str().ok_or(Error::Definition)?;
            *self.modifiers.entry(stat).or_default() +=
                p["value"].as_f64().ok_or(Error::Definition)?;
        }
        Ok(())
    }
    fn view(self) -> Result<Value> {
        if self.ranks.len() != 6 {
            return Err(Error::Definition);
        }
        Ok(
            json!({"anchors":self.anchors,"skills":self.skills,"rankIds":self.ranks.into_values().collect::<Vec<_>>(),"traceBonuses":self.modifiers}),
        )
    }
}
fn points(data: &Value, who: &Value, rank: Eidolon, out: &mut Value) -> Result<Value> {
    let cid = id(&who["id"])?;
    let mut skills = ids(&who["skills"])?;
    let mut levels = BTreeMap::new();
    let mut bonuses = BTreeMap::new();
    let mut alts = BTreeSet::new();
    let mut forms = BTreeMap::<&str, Form>::new();
    let mut applied = BTreeMap::<&str, Vec<&str>>::new();
    for key in ids(&who["skill_trees"])? {
        let t = row(&data["character_skill_trees"], key)?;
        let owner = key
            .get(..key.len().saturating_sub(3))
            .ok_or(Error::Definition)?;
        if owner != cid {
            alts.insert(owner);
        }
        let form = forms.entry(owner).or_default();
        form.add_trace(key, t)?;
        let n = t["max_level"].as_u64().ok_or(Error::Definition)?;
        for link in array(&t["level_up_skills"])? {
            let skill = id(&link["id"])?;
            if link["num"] != 1 || levels.insert(skill, (n, key)).is_some() {
                return Err(Error::Definition);
            }
            skills.insert(skill);
            form.skills.insert(skill);
        }
        out["traces"][key] = select(
            t,
            &[
                "id",
                "name",
                "anchor",
                "max_level",
                "params",
                "pre_points",
                "level_up_skills",
                "levels",
            ],
        );
    }
    let mut stars = ids(&who["ranks"])?;
    for owner in &alts {
        for n in 1..=6 {
            let k = format!("{owner}{n:02}");
            let r = row(&data["character_ranks"], &k)?;
            stars.insert(id(&r["id"])?);
        }
    }
    for key in &stars {
        let r = row(&data["character_ranks"], key)?;
        let n = r["rank"]
            .as_u64()
            .filter(|n| (1..=6).contains(n))
            .ok_or(Error::Definition)?;
        let owner = key
            .get(..key.len().saturating_sub(2))
            .ok_or(Error::Definition)?;
        let form = forms.get_mut(owner).ok_or(Error::Definition)?;
        if form.ranks.insert(n, *key).is_some() {
            return Err(Error::Definition);
        }
        for link in array(&r["level_up_skills"])? {
            let skill = id(&link["id"])?;
            skills.insert(skill);
            let delta = link["num"]
                .as_u64()
                .filter(|n| *n <= 15)
                .ok_or(Error::Definition)?;
            if n <= u64::from(rank.get()) {
                *bonuses.entry(skill).or_insert(0_u64) += delta;
                applied.entry(skill).or_default().push(key);
            }
        }
        out["eidolons"][key] = select(r, &["id", "name", "rank", "level_up_skills"]);
    }
    let mut selected = json!({});
    for key in &skills {
        let s = row(&data["character_skills"], key)?;
        let rows = array(&s["params"])?;
        let max = s["max_level"].as_u64().ok_or(Error::Definition)?;
        if !rows.is_empty() && rows.len() as u64 != max {
            return Err(Error::Definition);
        }
        let bonus = bonuses.get(key).copied().unwrap_or_default();
        let source = levels.get(key);
        let base = source.map(|x| x.0).or_else(|| (max == 1).then_some(1));
        let level = base
            .map(|v| v.saturating_add(bonus).min(max))
            .filter(|v| *v > 0);
        let values = level.and_then(|n| rows.get((n - 1) as usize));
        selected[key] = json!({"baseLevel":base,"rankBonus":bonus,"level":level,"params":values,
            "traceId":source.map(|x|x.1),"appliedRanks":applied.remove(key).unwrap_or_default()});
        out["skills"][key] = select(
            s,
            &[
                "id",
                "name",
                "element",
                "type",
                "type_text",
                "effect",
                "effect_text",
                "max_level",
                "params",
            ],
        );
    }
    let growth = row(&data["character_promotions"], cid)?;
    let mut result = select(
        who,
        &[
            "id",
            "name",
            "path",
            "element",
            "rarity",
            "tag",
            "max_sp",
            "skill_trees",
            "skills",
            "ranks",
        ],
    );
    result["promotions"] = growth["values"].clone();
    result["forms"] = json!({});
    for (owner, form) in forms {
        result["forms"][owner] = form.view()?;
    }
    result["unlinkedSkills"] = json!(skills
        .iter()
        .filter(|k| !levels.contains_key(*k))
        .collect::<Vec<_>>());
    result["alternateForms"] = json!(alts);
    result["rankIds"] = json!(stars);
    result["resolved"] = selected;
    Ok(result)
}
impl Catalog {
    pub fn combat_data(&self, root: &Path, only: Option<&str>, rank: Eidolon) -> Result<Value> {
        let dir = if self.manifest()["schema"] == 2 {
            root.join("releases").join(self.fingerprint())
        } else {
            root.to_path_buf()
        };
        let data = self.raw(&dir)?;
        let mut out = json!({"release":self.fingerprint(),"eidolon":rank.get(),"characters":{},"skills":{},"traces":{},"eidolons":{}});
        let tables = [
            ("characters", "characters"),
            ("skills", "character_skills"),
            ("traces", "character_skill_trees"),
            ("eidolons", "character_ranks"),
        ];
        for (key, c) in data["characters"].as_object().ok_or(Error::Definition)? {
            if only.is_some_and(|id| key != id) {
                continue;
            }
            if c["id"] != *key {
                return Err(Error::Definition);
            }
            let profile = points(&data, c, rank, &mut out)?;
            out["characters"][key] = profile;
        }
        if out["characters"].as_object().is_none_or(|o| o.is_empty()) {
            return Err(Error::Definition);
        }
        for (name, source) in tables {
            let n = out[name].as_object().ok_or(Error::Definition)?.len();
            if only.is_none() && n != data[source].as_object().ok_or(Error::Definition)?.len() {
                return Err(Error::Count(source.into()));
            }
            out["counts"][name] = json!(n);
        }
        Ok(out)
    }
}
#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn complete_and_rank_adjusted() {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let db = Catalog::active(&root).unwrap();
    for n in 0..=6 {
        let e = Eidolon::try_from(n).unwrap();
        let doc = db.combat_data(&root, None, e).unwrap();
        assert_eq!(
            doc["counts"],
            json!({"characters":101,"skills":827,"traces":2026,"eidolons":666})
        );
        assert_eq!(
            doc["characters"]
                .as_object()
                .unwrap()
                .values()
                .map(|v| v["forms"].as_object().unwrap().len())
                .sum::<usize>(),
            111
        );
        let mask = &doc["characters"]["1306"];
        assert_eq!(mask["forms"]["11306"]["anchors"]["Point02"], "11306002");
        assert_eq!(mask["resolved"]["130602"]["traceId"], "1306002");
        assert_eq!(
            mask["resolved"]["1130602"]["appliedRanks"],
            if n >= 3 {
                json!(["1130603"])
            } else {
                json!([])
            }
        );
        assert_eq!(
            doc["characters"]["8008"]["resolved"]["1800701"]["traceId"],
            "8008301"
        );
        assert!(doc["characters"]["1407"]["max_sp"].is_null());
        assert!(doc["characters"]["8008"]["resolved"]["1800701"].is_object());
        assert!(doc["characters"]["1306"]["resolved"]["130606"]["params"].is_null());
        for (id, c) in doc["characters"].as_object().unwrap() {
            let forms = c["forms"].as_object().unwrap();
            let mut linked = ids(&c["unlinkedSkills"]).unwrap();
            for form in forms.values() {
                for skill in ids(&form["skills"]).unwrap() {
                    assert!(linked.insert(skill));
                    let trace = &c["resolved"][skill]["traceId"];
                    assert!(form["anchors"]
                        .as_object()
                        .unwrap()
                        .values()
                        .any(|v| v == trace));
                }
                assert_eq!(ids(&form["rankIds"]).unwrap().len(), 6);
            }
            assert_eq!(linked.len(), c["resolved"].as_object().unwrap().len());
            if n == 0 {
                use star_domain::equipment::BuildSource;
                let (_, bonuses) = db.training(id).unwrap();
                let mut expected = json!({});
                for (stat, value) in bonuses.entries() {
                    expected[json!(stat).as_str().unwrap()] = json!(value);
                }
                assert_eq!(forms[id]["traceBonuses"], expected, "{id}");
            }
            let input = db.inputs(&id.clone().try_into().unwrap(), e).unwrap();
            for (key, skill) in &input.linked {
                let row = &c["resolved"][key];
                assert_eq!(row["level"], skill.level, "{id} {key} E{n}");
                let actual: Vec<f64> = serde_json::from_value(row["params"].clone()).unwrap();
                assert_eq!(actual, skill.params, "{id} {key} E{n}");
            }
            if id == "1213" {
                let mut enhanced = vec![];
                for key in ["121308", "121310", "121312"] {
                    let s = &input.linked[key];
                    assert_eq!(s.level, input.skills.basic.level);
                    enhanced.extend_from_slice(&s.params);
                }
                assert_eq!(enhanced, input.enhanced);
            }
            let v = input.skills;
            for (i, s) in [v.basic, v.skill, v.ult, v.talent].iter().enumerate() {
                let row = &c["resolved"][format!("{id}0{}", i + 1)];
                assert_eq!(row["level"], s.level, "{id} {i} E{n}");
                let actual: Vec<f64> = serde_json::from_value(row["params"].clone()).unwrap();
                assert_eq!(actual, s.params, "{id} {i} E{n}");
            }
        }
    }
    assert!(db
        .combat_data(&root, Some("no"), Eidolon::try_from(0).unwrap())
        .is_err());
}
