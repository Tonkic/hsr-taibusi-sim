use super::*;
use sources::{blob, tree, Checked};
use star_domain::equipment::{BuildSource, Slot};
use std::collections::{BTreeMap, BTreeSet};
fn character_path(path: &str) -> bool {
    let Some((id, name)) = path
        .strip_prefix("src/lib/conditionals/character/")
        .and_then(|x| x.strip_suffix(".ts"))
        .and_then(|x| x.split_once('/'))
    else {
        return false;
    };
    !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
        && !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric())
        && !name.ends_with("B1")
}
fn assemble(
    get: &dyn Fetch,
    checked: &Checked,
    current: &Catalog,
    old: &Value,
    cache: Option<&Path>,
) -> Result<(Value, Value)> {
    let lock = current.manifest();
    let mut t = json!({});
    let mut inputs = json!({});
    let mut blobs = json!({});
    let mut algorithms = json!({});
    let sr: BTreeMap<_, _> = pinned::INPUTS
        .iter()
        .map(|(k, _)| {
            let (area, name) = k.split_once('-').unwrap();
            (format!("{area}/cn/{name}.json"), name)
        })
        .collect();
    for name in ["starrailres", "fribbels"] {
        let h = &checked.heads[name];
        let star = name == "starrailres";
        if lock["schema"] == 2 && h["sha"] == lock["sources"][name]["sha"] {
            if star {
                for &k in sr.values() {
                    t[k] = old[k].clone();
                }
            } else {
                t["scoring_profiles"] = old["scoring_profiles"].clone();
                algorithms = lock["reference_algorithms"].clone();
            }
            for (key, id) in object(&lock["blobs"])? {
                if sr.contains_key(key) == star {
                    inputs[key] = lock["inputs"][key].clone();
                    blobs[key] = id.clone();
                }
            }
            continue;
        }
        let index = tree(get, h)?;
        if !star {
            for (k, v) in &index {
                if (k.starts_with("src/lib/relics/scoring/") || k.starts_with("src/lib/sets/"))
                    && k.ends_with(".ts")
                {
                    algorithms[k] = json!(v);
                }
            }
        }
        let paths: Vec<_> = if star {
            sr.keys().collect()
        } else {
            index.keys().filter(|s| character_path(s)).collect()
        };
        if paths.is_empty() || paths.len() > 1024 {
            return Err(Invalid("上游文件数量异常"));
        }
        let mut profiles = Map::new();
        for path in paths {
            let id = index.get(path).ok_or(Invalid("上游目录缺少必要文件"))?;
            let raw = blob(get, h, path, id, cache)?;
            inputs[path] = digest(&raw).into();
            blobs[path] = json!(id);
            if star {
                let mut table = serde_json::from_slice(&raw)?;
                compact(&mut table);
                t[sr[path]] = table;
            } else {
                for (id, rule) in profiles::extract(&raw)? {
                    if profiles.insert(id, rule).is_some() {
                        return Err(Invalid("重复的角色评分 ID"));
                    }
                }
            }
        }
        if !star {
            t["scoring_profiles"] = Value::Object(profiles);
        }
    }
    for &name in sr.values() {
        let rows = object(&t[name])?;
        if object(&old[name])?.keys().any(|k| !rows.contains_key(k)) {
            return Err(Invalid("上游移除了已有 ID，需要人工核查"));
        }
    }
    let nano = &checked.report["nanoka"];
    let files = &checked.files;
    let params = nanoka(&super::checked(
        files["nanoka_relicset.json"].clone(),
        text(&nano["sha256"])?,
    )?)?;
    t["fribbels_set_ids"] = serde_json::from_slice(&files["fribbels_set_ids.json"])?;
    let catalog: Value = serde_json::from_slice(&files["catalog.json"])?;
    let mut sets = object(&catalog["sets"])?.clone();
    for (sid, r) in object(&t["relic_sets"])? {
        let item = sets.entry(sid).or_insert_with(
            || json!({"id":sid,"kind":if sid.starts_with('1'){"cavern"}else{"planar"}}),
        );
        if !item.is_object() {
            return Err(Invalid("非法套装记录"));
        }
        item["name_zh"] = r["name"].clone();
        item["properties"] = r["properties"].clone();
        item["starrailres_available"] = true.into();
        item["catalog_status"] = json!("starrailres");
        let mut sources = vec![];
        for v in item["data_sources"]
            .as_array()
            .into_iter()
            .flatten()
            .chain([&json!("starrailres")])
        {
            if !sources.contains(v) {
                sources.push(v.clone());
            }
        }
        if let Some(p) = params.get(sid) {
            let mut effects = json!({});
            for (k, x) in object(p)? {
                effects[k] = json!({"parameters":x});
            }
            item["nanoka_effects"] = effects;
            if !sources.contains(&json!("nanoka")) {
                sources.push(json!("nanoka"));
            }
        } else if checked.report["channel"] != "playsage" {
            return Err(Invalid(
                "所选 Nanoka 参数表缺少当前可装备套装，请检查来源版本",
            ));
        }
        item["data_sources"] = Value::Array(sources);
    }
    t["sets"] = Value::Object(sets);
    compact(&mut t["sets"]);
    t["nanoka_relicset"] = params;
    let mut sources = checked.heads.clone();
    let updated = text(&sources["starrailres"]["commit_time"])?
        .max(text(&sources["fribbels"]["commit_time"])?)
        .to_string();
    sources["nanoka"] = nano.clone();
    let manifest = json!({"schema":2,"sources":sources,"updated_at":updated,"blobs":blobs,"inputs":inputs,"reference_algorithms":algorithms,"playsage":checked.local});
    Ok((t, manifest))
}
fn diff(
    current: &Catalog,
    candidate: &Catalog,
    before: &mut Value,
    after: &Value,
) -> Result<Value> {
    if before.get("scoring_profiles").is_none() {
        let mut scores = json!({});
        for k in object(&before["characters"])?.keys() {
            if let Some(p) = current.profile(k) {
                scores[k] = json!({"weights":p.weights,"source":p.source,"mains":p.mains});
            }
        }
        before["scoring_profiles"] = scores;
    }
    let mut changes = json!({});
    for (name, rows) in object(after)? {
        let a = object(&before[name])?;
        let b = object(rows)?;
        let added = b.keys().filter(|k| !a.contains_key(*k)).collect::<Vec<_>>();
        let removed = a.keys().filter(|k| !b.contains_key(*k)).collect::<Vec<_>>();
        let modified = a
            .keys()
            .filter(|k| b.get(*k).is_some_and(|v| v != &a[*k]))
            .collect::<Vec<_>>();
        if !(added.is_empty() && removed.is_empty() && modified.is_empty()) {
            changes[name] = json!({"added":added,"removed":removed,"modified":modified});
        }
    }
    let mut changed = vec![];
    for k in object(&after["characters"])?.keys() {
        let Some(a) = current.profile(k) else {
            changed.push(k);
            continue;
        };
        let b = candidate.profile(k).ok_or(Invalid("缺少评分配置"))?;
        let signature = |p: &star_domain::equipment::Profile| {
            Slot::ALL.map(|s| {
                p.mains
                    .get(&s)
                    .into_iter()
                    .flatten()
                    .copied()
                    .collect::<BTreeSet<_>>()
            })
        };
        if a.weights != b.weights || signature(a) != signature(b) {
            changed.push(k);
        }
    }
    let mut rules = BTreeSet::new();
    let old = &current.manifest()["reference_algorithms"];
    let new = &candidate.manifest()["reference_algorithms"];
    if let Some(m) = old.as_object().filter(|m| !m.is_empty()) {
        for key in m.keys().chain(object(new)?.keys()) {
            if old[key] != new[key] {
                rules.insert(key);
            }
        }
    }
    Ok(
        json!({"candidate":candidate.fingerprint(),"counts":candidate.manifest()["counts"],"changed_profiles":changed,"changes":changes,"upstream_reference_changes":rules,"algorithm_code_imported":false}),
    )
}
pub(super) fn stage(
    root: &Path,
    get: &dyn Fetch,
    checked: &Checked,
    cache: Option<&Path>,
) -> Result<Value> {
    if !checked.eligible() {
        return Err(Invalid("检查结果已过期，请重新检查"));
    }
    let active = text(&checked.report["active"])?;
    let current = release::open(root, active)?;
    let mut old = current.raw(&release::dir(root, active))?;
    let (tables, mut lock) = assemble(get, checked, &current, &old, cache)?;
    let releases = root.join("releases");
    fs::create_dir_all(&releases)?;
    let tmp = tempfile::tempdir_in(&releases)?;
    let dir = tmp.path().join("candidate");
    pinned::payload(&dir, &tables, &checked.files[YAML], &mut lock)?;
    let id = Catalog::json_digest(&lock);
    let dest = releases.join(&id);
    let db = if dest.try_exists()? {
        Catalog::release(root, &id)?
    } else {
        Catalog::load(&dir, Some(&id), false)?
    };
    release::admit(root, &db, &tables)?;
    let mut report = diff(&current, &db, &mut old, &tables)?;
    report["coverage"] = release::coverage(&db, &db.directory(root)?)?;
    get.checkpoint()?;
    if pointer(root)?["active"] != active {
        return Err(Invalid("准备期间当前版本已变，请重新检查"));
    }
    if dir.try_exists()? && !dest.try_exists()? {
        fs::rename(dir, dest)?;
    }
    if pointer(root)?["active"] != active {
        return Err(Invalid("准备期间当前版本已变，请重新检查"));
    }
    Ok(report)
}
