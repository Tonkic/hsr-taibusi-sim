//! Schema 1 and the pinned expansion have independent source hashes.
use super::*;
const ORIGINAL: &str = "dbe8cdfcfb0bf657b9fe1cf92d5537f118ccb487";
const DELTA: &str = "47227e0b17da0e97a112c2c0bced77173bac7af8";
const EXTRA: &[(&str, &str)] = &[
    (
        "index_min-characters",
        "6ca9cb6100d8286d891dcd5917f816965685250454a8f4fbbd23942eef91436d",
    ),
    (
        "index_min-character_ranks",
        "813d31a2814ca91b51e45a5f05f50ce3e403b495aa6f284528bca4f3c5084208",
    ),
    (
        "index_min-character_skill_trees",
        "9ad470e81c9c71212b6c13f24d015ec266d97164b1885b26b3429fdbd725bdfe",
    ),
    (
        "index_min-light_cone_promotions",
        "89ddcec77fa766527b8e55c3cdfb9863dfed30e6a178dcbe164447a635bf89f6",
    ),
    (
        "index_new-character_skills",
        "91e5e1b9f8456dceb4b0673f1d0362c6eeac2f0e50a0250d458cac08526262e0",
    ),
    (
        "index_new-light_cone_ranks",
        "68ccfd7363ca15d3f04682a9fdce9841ff5db1252b1ea7c7c0926501bfa84415",
    ),
    (
        "index_new-light_cones",
        "5943c783f5f27b55f4402b56b02a72273316a6ac971f0dc23553af4f6c8058f1",
    ),
];
pub(super) const INPUTS: &[(&str, &str)] = &[
    (
        "index_min-character_promotions",
        "a2179b6be136c60d5c81efa1c05f1ecedd1f7d38deb0f9adc4f4631050be3212",
    ),
    (
        "index_min-character_ranks",
        "43efaed6ff5cbf20dc9cb8c6ea828f5b3490b70362c194351107325363a3f1d9",
    ),
    (
        "index_min-character_skill_trees",
        "19cb62ae4ebbb29a49d9e56847b8d126ee4d472a3380944a19161c82a282ffdd",
    ),
    (
        "index_min-characters",
        "91fbb3f38f9ea447e087ffb86ea66365fcea9ba6e6170d5c599dda196fe972d1",
    ),
    (
        "index_min-light_cone_promotions",
        "839e97b14ee9c36a43cf7998858556fc3204ae7f540e6f9da86f1046577d2e49",
    ),
    (
        "index_min-relic_main_affixes",
        "b7bd60c459b67814048d13be368e2ec24355f9e4ff9d8ef872676990dc7fc52b",
    ),
    (
        "index_min-relic_sets",
        "6d7193ac5aaf7ce2142cc4d0cc08398044aa86c94ffedeb5ba41803065d1ed0b",
    ),
    (
        "index_min-relic_sub_affixes",
        "1e6b25427093179df90a0a474093fb11cb233c02cd8edfef40d8131ebc51a083",
    ),
    (
        "index_min-relics",
        "a4821b61cf0ca5f21d245fa188501732e7f3d6c3e15822799ea34c7a8e724fa7",
    ),
    (
        "index_new-character_skills",
        "c52980a47c4d73a66cb151a0bd218ef16843bacd16fd32535f1498695418694c",
    ),
    (
        "index_new-light_cone_ranks",
        "d24bb2733fa0b1a7f995ebe26c4a66514b2f14923b492d8d218f57e4114f0325",
    ),
    (
        "index_new-light_cones",
        "b718ac908a4201467c25b3f00c923d3653c07dfe94779d6795131f51811405ed",
    ),
];
fn supplement(
    cache: Option<&Path>,
    rev: &str,
    pins: &[(&str, &str)],
    tables: &mut Value,
    inputs: &mut Value,
) -> Result<()> {
    let http = Http::new();
    for &(label, hash) in pins {
        let (folder, name) = label.split_once('-').unwrap();
        let path = format!("{folder}/cn/{name}.json");
        let raw = match cache {
            Some(dir) => read(&dir.join(format!("{label}.json")), MAX)?,
            None => star(&http, rev, &path)?,
        };
        tables[name] = serde_json::from_slice(&checked(raw, hash)?)?;
        inputs[path] = json!(hash);
    }
    Ok(())
}
pub(super) fn references(t: &Value) -> Result<()> {
    for (name, growth) in [
        ("characters", "character_promotions"),
        ("light_cones", "light_cone_promotions"),
        ("light_cones", "light_cone_ranks"),
    ] {
        if !object(&t[name])?.keys().eq(object(&t[growth])?.keys()) {
            return Err(Invalid("成长表 ID 不匹配"));
        }
    }
    for c in object(&t["characters"])?.values() {
        for field in ["skills", "ranks", "skill_trees"] {
            for id in list(&c[field])? {
                if t[format!("character_{field}")].get(text(id)?).is_none() {
                    return Err(Invalid("角色引用缺失"));
                }
            }
        }
    }
    for r in object(&t["relics"])?.values() {
        for (field, name) in [
            ("set_id", "relic_sets"),
            ("main_affix_id", "relic_main_affixes"),
            ("sub_affix_id", "relic_sub_affixes"),
        ] {
            if t[name].get(text(&r[field])?).is_none() {
                return Err(Invalid("遗器引用缺失"));
            }
        }
    }
    Ok(())
}
pub(super) fn payload(dir: &Path, t: &Value, profile: &[u8], lock: &mut Value) -> Result<()> {
    let mut counts = json!({});
    let mut outputs = json!({});
    for (k, table) in object(t)? {
        if !k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            return Err(Invalid("无效表名"));
        }
        let raw = encode(table);
        let name = format!("{k}.json");
        counts[k] = object(table)?.len().into();
        outputs[&name] = digest(&raw).into();
        write(&dir.join(name), &raw, false)?;
    }
    write(&dir.join(YAML), profile, false)?;
    outputs[YAML] = digest(profile).into();
    lock["outputs"] = outputs;
    lock["counts"] = counts;
    let mut manifest = serde_json::to_vec_pretty(lock)?;
    manifest.push(b'\n');
    write(&dir.join("snapshot.json"), &manifest, false)
}
pub fn import(source: &Path, cache: Option<&Path>, output: &Path) -> Result<Value> {
    if output.try_exists()? && fs::read_dir(output)?.next().is_some() {
        return Err(Invalid("请选择空的暂存目录，不覆盖已有数据"));
    }
    let db = source.join("data/hsr/relic_database");
    let raw = read(&db.join("manifest.json"), MAX)?;
    let m: Value = serde_json::from_slice(&raw)?;
    if m["sources"]["starrailres"]["sha"] != ORIGINAL {
        return Err(Invalid("StarRailRes 来源版本不符"));
    }
    let mut t = json!({});
    let mut inputs = json!({"manifest.json":digest(&raw)});
    let mut local = |dir: &Path, name: &str| -> Result<Vec<u8>> {
        let mut matches = object(&m["files"])?
            .iter()
            .filter(|(p, _)| p.rsplit(['/', '\\']).next() == Some(name));
        let hash = text(matches.next().ok_or(Invalid("缺少来源摘要"))?.1)?;
        if matches.next().is_some() {
            return Err(Invalid("重复来源文件名"));
        }
        let raw = checked(read(&dir.join(name), MAX)?, hash)?;
        inputs[name] = json!(hash);
        Ok(raw)
    };
    for key in [
        "catalog",
        "character_promotions",
        "fribbels_set_ids",
        "nanoka_relicset",
        "relic_main_affixes",
        "relic_sub_affixes",
        "relic_sets",
        "relics",
    ] {
        let raw = local(&db, &format!("{key}.json"))?;
        t[key] = if key == "nanoka_relicset" {
            nanoka(&raw)?
        } else {
            serde_json::from_slice(&raw)?
        };
    }
    let profile = local(&source.join("game_packs/hsr/relic_scoring"), YAML)?;
    let catalog = t.as_object_mut().unwrap().remove("catalog").unwrap();
    if catalog["sources"] != m["sources"] {
        return Err(Invalid("目录与清单来源不一致"));
    }
    t["sets"] = catalog["sets"].clone();
    supplement(cache, ORIGINAL, EXTRA, &mut t, &mut inputs)?;
    compact(&mut t);
    references(&t)?;
    let mut lock = json!({"schema":1,"updated_at":m["updated_at"],"sources":m["sources"],"active_profile_count":m["active_profile_count"],"inputs":inputs,"supplementary":m["corroborated_new_set_ids"]});
    fs::create_dir_all(output)?;
    let staging = tempfile::tempdir_in(output)?;
    payload(staging.path(), &t, &profile, &mut lock)?;
    Catalog::builtin(staging.path(), false)?;
    for name in object(&lock["outputs"])?
        .keys()
        .map(String::as_str)
        .chain(["snapshot.json"])
    {
        fs::hard_link(staging.path().join(name), output.join(name))?;
    }
    Ok(lock["counts"].take())
}
pub fn expand(root: &Path, cache: Option<&Path>) -> Result<Value> {
    let dst = root.join("expansion.json");
    if dst.try_exists()? {
        return Err(Invalid("expansion.json 已存在"));
    }
    let manifest = read(&root.join("snapshot.json"), MAX)?;
    let lock: Value = serde_json::from_slice(&manifest)?;
    if lock["schema"] != 1 || lock["sources"]["starrailres"]["sha"] != ORIGINAL {
        return Err(Invalid("原始数值快照不匹配"));
    }
    let original = |name: &str| -> Result<Value> {
        let file = format!("{name}.json");
        Ok(serde_json::from_slice(&checked(
            read(&root.join(&file), MAX)?,
            text(&lock["outputs"][&file])?,
        )?)?)
    };
    let mut t = json!({});
    supplement(cache, DELTA, INPUTS, &mut t, &mut json!({}))?;
    compact(&mut t);
    references(&t)?;
    let mut changes = json!({});
    for (name, rows) in object(&t)? {
        let old = original(name)?;
        let new = object(rows)?;
        if object(&old)?.keys().any(|k| !new.contains_key(k)) {
            return Err(Invalid("扩展丢失原有 ID"));
        }
        changes[name] = Value::Object(
            new.iter()
                .filter(|(k, v)| old.get(*k) != Some(*v))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
    }
    let sets = original("sets")?;
    let mut updates = json!({});
    for (sid, row) in object(&changes["relic_sets"])? {
        let mut item = sets.get(sid).cloned().unwrap_or_else(
            || json!({"id":sid,"kind":if sid.starts_with('1'){"cavern"}else{"planar"}}),
        );
        let mut sources = item["data_sources"].as_array().cloned().unwrap_or_default();
        if !sources.iter().any(|x| x == "starrailres") {
            sources.push(json!("starrailres"));
        }
        let fields = json!({"name_zh":row["name"],"properties":row["properties"],"starrailres_available":true,"catalog_status":"starrailres","data_sources":sources});
        item.as_object_mut()
            .ok_or(Invalid("套装定义无效"))?
            .extend(object(&fields)?.clone());
        updates[sid] = item;
    }
    changes["sets"] = updates;
    let base = digest(&manifest);
    let raw = checked(
        encode(&json!({"revision":DELTA,"base":base,"tables":changes})),
        crate::catalog::EXPANSION,
    )?;
    checked(read(&root.join("snapshot.json"), MAX)?, &base)?;
    write(&dst, &raw, false)?;
    Ok(json!({"revision":DELTA,"base":base,"sha256":digest(&raw)}))
}
