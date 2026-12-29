//! Validate the locked data first, then project only the G1 character tables.
pub(crate) mod fingerprint;
use fingerprint::{digest, lock_id};
use serde::Deserialize;
use serde_json::{Map, Value};
use star_domain::equipment::{CharacterInputs, EquipmentTables, Modifiers, Property};
use star_domain::{CharacterDefinition, CharacterId, Eidolon, SkillInput, SkillInputs};
use std::{collections::BTreeMap, fs, io, path::Path};

pub(crate) const EXPANSION: &str =
    "65c9b4a98c2cc808cdae7cd137be4811c6a26be1301cdc39c5071e7a6074e091";
pub(crate) const YAML: &str = "relic_scoring.fribbels.generated.yaml";
const TABLES: &[&str] = &[
    "characters",
    "character_promotions",
    "character_ranks",
    "character_skill_trees",
    "character_skills",
    "fribbels_set_ids",
    "light_cone_promotions",
    "light_cone_ranks",
    "light_cones",
    "nanoka_relicset",
    "relic_main_affixes",
    "relic_sets",
    "relic_sub_affixes",
    "relics",
    "sets",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unable to read catalog file")]
    Io(#[from] io::Error),
    #[error("invalid catalog JSON")]
    Json(#[from] serde_json::Error),
    #[error("invalid manifest or table name")]
    Manifest,
    #[error("unknown or mismatched snapshot fingerprint")]
    Fingerprint,
    #[error("data digest mismatch: {0}")]
    Digest(String),
    #[error("row count mismatch: {0}")]
    Count(String),
    #[error("unknown or inconsistent character, trace, rank or skill definition")]
    Definition,
}

type Result<T> = std::result::Result<T, Error>;
type Tables = BTreeMap<String, Map<String, Value>>;

#[derive(Deserialize)]
struct Trace {
    anchor: String,
    max_level: u8,
    #[serde(default)]
    level_up_skills: Vec<Adjustment>,
    #[serde(default)]
    levels: Vec<TraceLevel>,
    #[serde(default)]
    params: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
struct TraceLevel {
    properties: Vec<Property>,
}
#[derive(Deserialize)]
struct Skill {
    params: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
struct Rank {
    level_up_skills: Vec<Adjustment>,
}
#[derive(Deserialize)]
struct Adjustment {
    id: String,
    num: u8,
}

pub struct Catalog {
    profiles: BTreeMap<String, star_domain::equipment::Profile>,
    directory: Value,
    lock: Value,
    fingerprint: String,
    characters: BTreeMap<String, CharacterDefinition>,
    traces: BTreeMap<String, Trace>,
    skills: BTreeMap<String, Skill>,
    ranks: BTreeMap<String, Rank>,
    equipment: EquipmentTables,
}

fn optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn verified(dir: &Path, name: &str, expected: &str) -> Result<Vec<u8>> {
    let raw = fs::read(dir.join(name))?;
    if digest(&raw) != expected {
        return Err(Error::Digest(name.into()));
    }
    Ok(raw)
}

fn tables(dir: &Path, lock: &Value, release: bool) -> Result<(Tables, String)> {
    let outputs = lock["outputs"].as_object().ok_or(Error::Manifest)?;
    let counts = lock["counts"].as_object().ok_or(Error::Manifest)?;
    let expected = TABLES.len() + usize::from(release);
    if outputs.len() != expected + 1 || counts.len() != expected {
        return Err(Error::Manifest);
    }
    // Filenames are owned by the adapter, never joined from arbitrary manifest keys.
    let yaml = verified(
        dir,
        YAML,
        outputs
            .get(YAML)
            .and_then(Value::as_str)
            .ok_or(Error::Manifest)?,
    )?;
    let yaml = String::from_utf8(yaml).map_err(|_| Error::Manifest)?;
    let mut result = Tables::new();
    for &table in TABLES.iter().chain(release.then_some(&"scoring_profiles")) {
        let name = format!("{table}.json");
        let expected = outputs
            .get(&name)
            .and_then(Value::as_str)
            .ok_or(Error::Manifest)?;
        let rows: Map<String, Value> = serde_json::from_slice(&verified(dir, &name, expected)?)?;
        if counts.get(table).and_then(Value::as_u64) != Some(rows.len() as u64) {
            return Err(Error::Count(name));
        }
        result.insert(table.into(), rows);
    }
    Ok((result, yaml))
}

fn expand(root: &Path, lock_bytes: &[u8], lock: &mut Value, data: &mut Tables) -> Result<()> {
    let Some(raw) = optional(&root.join("expansion.json"))? else {
        return Ok(());
    };
    if digest(&raw) != EXPANSION {
        return Err(Error::Digest("expansion.json".into()));
    }
    let delta: Value = serde_json::from_slice(&raw)?;
    if delta["base"] != digest(lock_bytes) {
        return Err(Error::Fingerprint);
    }
    for (name, patch) in delta["tables"].as_object().ok_or(Error::Manifest)? {
        let rows = data.get_mut(name).ok_or(Error::Manifest)?;
        rows.extend(patch.as_object().ok_or(Error::Manifest)?.clone());
        lock["counts"][name] = Value::from(rows.len());
    }
    lock["expansion"] = delta["revision"].clone();
    lock["expansion_sha256"] = EXPANSION.into();
    Ok(())
}

impl Catalog {
    pub fn active(root: &Path) -> Result<Self> {
        let Some(raw) = optional(&root.join("current.json"))? else {
            return Self::builtin(root, true);
        };
        let pointer: Value = serde_json::from_slice(&raw)?;
        match pointer["active"].as_str().ok_or(Error::Manifest)? {
            "builtin" => Self::builtin(root, true),
            version => Self::release(root, version),
        }
    }

    /// `expanded=false` selects the original, pre-expansion replay tables.
    pub fn builtin(root: &Path, expanded: bool) -> Result<Self> {
        Self::load(root, None, expanded)
    }

    pub fn release(root: &Path, version: &str) -> Result<Self> {
        if version.len() != 64
            || !version
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::Fingerprint);
        }
        Self::load(&root.join("releases").join(version), Some(version), false)
    }

    pub(crate) fn load(dir: &Path, version: Option<&str>, expanded: bool) -> Result<Self> {
        let raw = fs::read(dir.join("snapshot.json"))?;
        let mut lock: Value = serde_json::from_slice(&raw)?;
        if version.is_some_and(|v| lock_id(&lock) != v) {
            return Err(Error::Fingerprint);
        }
        if lock["schema"] != if version.is_some() { 2 } else { 1 } {
            return Err(Error::Manifest);
        }
        let (mut data, yaml) = tables(dir, &lock, version.is_some())?;
        if expanded {
            expand(dir, &raw, &mut lock, &mut data)?;
        }
        let profiles = directory::profiles(&yaml, data.get("scoring_profiles"))?;
        let directory = directory::project(&data, &lock, version)?;
        let mut take = |name: &str| data.remove(name).map(Value::Object).ok_or(Error::Manifest);
        let db = Self {
            fingerprint: lock_id(&lock),
            profiles,
            directory,
            lock,
            characters: serde_json::from_value(take("characters")?)?,
            traces: serde_json::from_value(take("character_skill_trees")?)?,
            skills: serde_json::from_value(take("character_skills")?)?,
            ranks: serde_json::from_value(take("character_ranks")?)?,
            equipment: EquipmentTables {
                character_promotions: serde_json::from_value(take("character_promotions")?)?,
                light_cone_promotions: serde_json::from_value(take("light_cone_promotions")?)?,
                light_cones: serde_json::from_value(take("light_cones")?)?,
                light_cone_ranks: serde_json::from_value(take("light_cone_ranks")?)?,
                relics: serde_json::from_value(take("relics")?)?,
                relic_main_affixes: serde_json::from_value(take("relic_main_affixes")?)?,
                relic_sub_affixes: serde_json::from_value(take("relic_sub_affixes")?)?,
                sets: serde_json::from_value(take("sets")?)?,
                nanoka_relicset: serde_json::from_value(take("nanoka_relicset")?)?,
            },
        };
        for (key, c) in &db.characters {
            if key != c.id.as_str() || c.skill_trees.iter().any(|id| !db.traces.contains_key(id)) {
                return Err(Error::Definition);
            }
        }
        Ok(db)
    }

    pub(crate) fn raw(&self, dir: &Path) -> Result<Value> {
        let release = self.lock["schema"] == 2;
        let raw = fs::read(dir.join("snapshot.json"))?;
        let mut lock: Value = serde_json::from_slice(&raw)?;
        let (mut data, _) = tables(dir, &lock, release)?;
        if !release {
            expand(dir, &raw, &mut lock, &mut data)?;
        }
        if lock != self.lock {
            return Err(Error::Fingerprint);
        }
        Ok(Value::Object(
            data.into_iter()
                .map(|(k, m)| (k, Value::Object(m)))
                .collect(),
        ))
    }
    pub(crate) fn reference_index(&self) -> &Value {
        &self.directory
    }
    pub fn manifest(&self) -> &Value {
        &self.lock
    }
    pub fn json_digest(value: &Value) -> String {
        lock_id(value)
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub fn character_count(&self) -> usize {
        self.characters.len()
    }
    pub fn character(&self, id: &CharacterId) -> Result<&CharacterDefinition> {
        self.characters.get(id.as_str()).ok_or(Error::Definition)
    }

    pub fn equipment(&self) -> &EquipmentTables {
        &self.equipment
    }

    /// Replay selection follows the active -> expanded -> original -> named release order.
    pub fn for_replay(root: &Path, fingerprint: &str) -> Result<Self> {
        if fingerprint.len() != 64
            || !fingerprint
                .bytes()
                .all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
        {
            return Err(Error::Fingerprint);
        }
        let current = Self::active(root)?;
        if current.fingerprint() == fingerprint {
            return Ok(current);
        }
        drop(current);
        for expanded in [true, false] {
            let candidate = Self::builtin(root, expanded)?;
            if candidate.fingerprint() == fingerprint {
                return Ok(candidate);
            }
        }
        if !root
            .join("releases")
            .join(fingerprint)
            .join("snapshot.json")
            .is_file()
        {
            return Err(Error::Fingerprint);
        }
        Self::release(root, fingerprint)
    }

    pub fn inputs(&self, id: &CharacterId, rank: Eidolon) -> Result<CharacterInputs> {
        let c = self.character(id)?;
        let skills = self.skill_inputs(id, rank)?;
        let mut bonuses = Modifiers::default();
        let mut linked = BTreeMap::new();
        for key in &c.skill_trees {
            if key.strip_prefix(id.as_str()).is_none_or(|s| s.len() != 3) {
                continue;
            }
            let trace = &self.traces[key];
            for link in &trace.level_up_skills {
                let Some(rows) = self
                    .skills
                    .get(&link.id)
                    .map(|s| &s.params)
                    .filter(|r| !r.is_empty())
                else {
                    continue;
                };
                let mut level = trace.max_level;
                for n in 1..=rank.get() {
                    let r = self
                        .ranks
                        .get(&format!("{}0{n}", id.as_str()))
                        .ok_or(Error::Definition)?;
                    for adj in r.level_up_skills.iter().filter(|x| x.id == link.id) {
                        level = level.saturating_add(adj.num);
                    }
                }
                let level = level.min(u8::try_from(rows.len()).map_err(|_| Error::Definition)?);
                if let Some(params) = level.checked_sub(1).and_then(|l| rows.get(l as usize)) {
                    linked.insert(
                        link.id.clone(),
                        SkillInput {
                            level,
                            params: params.clone(),
                        },
                    );
                }
            }
            let index = trace.max_level.checked_sub(1).ok_or(Error::Definition)?;
            bonuses.apply(
                &trace
                    .levels
                    .get(usize::from(index))
                    .ok_or(Error::Definition)?
                    .properties,
            );
        }
        let trace = |i: u8| {
            self.traces
                .get(&format!("{}10{i}", id.as_str()))
                .map(|t| t.params.first().cloned().unwrap_or_default())
                .ok_or(Error::Definition)
        };
        Ok(CharacterInputs {
            definition: c.clone(),
            bonuses,
            linked,
            enhanced: if id.as_str() == "1109" {
                self.skills
                    .get("110909")
                    .and_then(|s| s.params.get(usize::from(skills.skill.level - 1)))
                    .ok_or(Error::Definition)?
                    .clone()
            } else if id.as_str() == "1213" {
                // All three enhancements share Point01, including the E3 level increment.
                let mut rows = vec![];
                for (key, n) in [("121308", 1), ("121310", 2), ("121312", 2)] {
                    let row = self
                        .skills
                        .get(key)
                        .and_then(|s| s.params.get(usize::from(skills.basic.level - 1)))
                        .filter(|v| v.len() == n)
                        .ok_or(Error::Definition)?;
                    rows.extend_from_slice(row);
                }
                rows
            } else {
                vec![]
            },
            skills,
            traces: [trace(1)?, trace(2)?, trace(3)?],
        })
    }

    /// Return owned, rank-adjusted rows, never a mutable view of the locked tables.
    pub fn skill_inputs(&self, id: &CharacterId, eidolon: Eidolon) -> Result<SkillInputs> {
        let c = self.character(id)?;
        let cid = id.as_str();
        let mut anchors = BTreeMap::new();
        for key in &c.skill_trees {
            if key
                .strip_prefix(cid)
                .is_some_and(|suffix| suffix.len() == 3)
            {
                let t = &self.traces[key];
                if anchors.insert(t.anchor.as_str(), t.max_level).is_some() {
                    return Err(Error::Definition);
                }
            }
        }
        let read = |slot: u8| -> Result<SkillInput> {
            let skill_id = format!("{cid}0{slot}");
            let rows = &self.skills.get(&skill_id).ok_or(Error::Definition)?.params;
            let mut level = *anchors
                .get(format!("Point0{slot}").as_str())
                .ok_or(Error::Definition)?;
            let cap = u8::try_from(rows.len()).map_err(|_| Error::Definition)?;
            if !(1..=cap).contains(&level) {
                return Err(Error::Definition);
            }
            for rank in 1..=eidolon.get() {
                let r = self
                    .ranks
                    .get(&format!("{cid}0{rank}"))
                    .ok_or(Error::Definition)?;
                for change in &r.level_up_skills {
                    if change.id == skill_id {
                        level = level.saturating_add(change.num).min(cap);
                    }
                }
            }
            Ok(SkillInput {
                level,
                params: rows[usize::from(level - 1)].clone(),
            })
        };
        Ok(SkillInputs {
            basic: read(1)?,
            skill: read(2)?,
            ult: read(3)?,
            talent: read(4)?,
        })
    }
}

#[cfg(test)]
mod tests;

impl star_domain::equipment::BuildSource for Catalog {
    fn snapshot(&self) -> &str {
        self.fingerprint()
    }
    fn tables(&self) -> &EquipmentTables {
        self.equipment()
    }
    fn definition(&self, id: &str) -> Option<&CharacterDefinition> {
        self.characters.get(id)
    }
    fn anchor(&self, id: &str) -> Option<&str> {
        Some(&self.traces.get(id)?.anchor)
    }
    fn profile(&self, id: &str) -> Option<&star_domain::equipment::Profile> {
        self.profiles.get(id)
    }
    fn training(&self, id: &str) -> Option<([u8; 4], Modifiers)> {
        let mut nodes = BTreeMap::new();
        let mut bonuses = Modifiers::default();
        for key in &self.characters.get(id)?.skill_trees {
            if key.strip_prefix(id).is_none_or(|s| s.len() != 3) {
                continue;
            }
            let t = self.traces.get(key)?;
            if nodes.insert(t.anchor.as_str(), t.max_level).is_some() {
                return None;
            }
            bonuses.apply(
                &t.levels
                    .get(usize::from(t.max_level.checked_sub(1)?))?
                    .properties,
            );
        }
        Some((
            [
                *nodes.get("Point01")?,
                *nodes.get("Point02")?,
                *nodes.get("Point03")?,
                *nodes.get("Point04")?,
            ],
            bonuses,
        ))
    }
    fn params(&self, id: &str, slot: usize, level: u8) -> Option<&[f64]> {
        Some(
            self.skills
                .get(&format!("{id}0{slot}"))?
                .params
                .get(usize::from(level.checked_sub(1)?))?,
        )
    }
}
mod directory;
