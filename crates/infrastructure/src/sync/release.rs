use super::*;
use star_domain::equipment::BuildSource;
use std::{collections::BTreeSet, path::PathBuf};
pub(super) fn hash(id: &str, n: usize) -> bool {
    id.len() == n && id.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
fn valid(id: &str) -> bool {
    id == "builtin" || hash(id, 64)
}
pub fn pointer(root: &Path) -> Result<Value> {
    let raw = match read(&root.join("current.json"), 4096) {
        Ok(r) => r,
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({"active":"builtin","previous":null}))
        }
        Err(e) => return Err(e),
    };
    let p: Value = serde_json::from_slice(&raw)?;
    if !valid(text(&p["active"])?) || !p["previous"].is_null() && !valid(text(&p["previous"])?) {
        return Err(Invalid("Invalid data version"));
    }
    Ok(json!({"active":p["active"],"previous":p["previous"]}))
}
pub(super) fn dir(root: &Path, id: &str) -> PathBuf {
    if id == "builtin" {
        root.to_owned()
    } else {
        root.join("releases").join(id)
    }
}
pub(super) fn open(root: &Path, id: &str) -> Result<Catalog> {
    Ok(if id == "builtin" {
        Catalog::builtin(root, true)?
    } else {
        Catalog::release(root, id)?
    })
}
fn numeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
pub(super) fn admit(root: &Path, db: &Catalog, t: &Value) -> Result<()> {
    pinned::references(t)?;
    let release = db.manifest()["schema"] == 2;
    if release {
        for id in object(&t["characters"])?.keys() {
            if t["scoring_profiles"].get(id).is_none() {
                return Err(Invalid("缺少角色评分配置"));
            }
        }
        for name in [
            "characters",
            "character_skills",
            "light_cones",
            "relics",
            "relic_sets",
            "light_cone_ranks",
        ] {
            for (key, row) in object(&t[name])? {
                let label = text(
                    &row[if name == "light_cone_ranks" {
                        "skill"
                    } else {
                        "name"
                    }],
                )?;
                if !numeric(key) || label.contains(['<', '>', '"']) {
                    return Err(Invalid("无效的标识或名称"));
                }
                if name == "relic_sets"
                    && !matches!(
                        (key.as_bytes()[0], list(&row["properties"])?.len()),
                        (b'1', 2) | (b'3', 1)
                    )
                {
                    return Err(Invalid("不支持的套装层级"));
                }
            }
        }
        for name in ["relic_main_affixes", "relic_sub_affixes"] {
            for (id, group) in object(&t[name])? {
                if !numeric(id) || object(&group["affixes"])?.keys().any(|k| !numeric(k)) {
                    return Err(Invalid("词条编号无效"));
                }
            }
        }
    }
    star_application::data::validate(db, db.directory(root)?, release, Catalog::json_digest)
        .map_err(Error::Business)
}
struct Guard(PathBuf);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn commit(root: &Path, expected: &Value, target: &str) -> Result<Value> {
    let path = root.join(".switch.lock");
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                Invalid("切换锁已存在，请检查并发更新或中断遗锁")
            } else {
                e.into()
            }
        })?;
    let _guard = Guard(path);
    let active = pointer(root)?;
    if active != *expected {
        return Err(Invalid("Active version changed during update; check again"));
    }
    if active["active"] == target {
        return Ok(active);
    }
    let next = json!({"active":target,"previous":active["active"]});
    write(&root.join("current.json"), &encode(&next), true)?;
    Ok(next)
}
pub fn switch(root: &Path, expected: &Value, target: &str) -> Result<Value> {
    let db = open(root, target)?;
    let t = db.raw(&dir(root, target))?;
    admit(root, &db, &t)?;
    commit(root, expected, target)
}
pub(super) fn coverage(db: &Catalog, d: &Value) -> Result<Value> {
    let params = &db.equipment().nanoka_relicset;
    let sets = object(&d["sets"])?;
    let extra = params
        .keys()
        .filter(|k| !sets.contains_key(*k))
        .collect::<Vec<_>>();
    let missing = sets
        .keys()
        .filter(|k| !params.contains_key(*k))
        .collect::<Vec<_>>();
    let empty = params
        .iter()
        .filter(|(_, v)| v.values().all(Vec::is_empty))
        .map(|(k, _)| k)
        .collect::<Vec<_>>();
    Ok(json!({"extra":extra,"missing":missing,"empty":empty}))
}
pub(super) fn image(folder: &Path, v: &Value, ext: &str) -> bool {
    v.as_str().is_some_and(|id| {
        hash(id, 64)
            && read(&folder.join(format!("{id}.{ext}")), 16 * 1024 * 1024)
                .is_ok_and(|b| digest(&b) == id)
    })
}
pub(super) fn cached(file: &Path) -> Value {
    read(file, 8 * 1024 * 1024)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}
pub(super) fn avatar_url(url: &str) -> bool {
    let Some((host, path)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return false;
    };
    if !matches!(
        host,
        "act-webstatic.hoyoverse.com" | "act-upload.hoyoverse.com" | "upload-static.hoyoverse.com"
    ) {
        return false;
    }
    path.strip_suffix(".png")
        .or_else(|| path.strip_suffix(".gif?x-oss-process=image/format,png"))
        .is_some_and(|p| {
            p.contains('/')
                && p.split('/').all(|s| {
                    !s.is_empty()
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                })
        })
}
pub fn status(root: &Path, full: bool) -> Result<Value> {
    let p = pointer(root)?;
    let db = open(root, text(&p["active"])?)?;
    let lock = db.manifest();
    let d = db.directory(root)?;
    let chars = object(&d["characters"])?;
    let profiles = chars.keys().filter(|k| db.profile(k).is_some()).count();
    let mut result = json!({"active":p["active"],"previous":p["previous"],"sources":lock["sources"],"expansion":lock["expansion"],"playsage":lock["playsage"].get("updated_at").unwrap_or(&lock["updated_at"]),"profiles":profiles,"counts":lock["counts"]});
    result["counts"]["scoring_profiles"] = profiles.into();
    if !full {
        return Ok(result);
    }
    result["coverage"] = coverage(&db, &d)?;
    result["kits"] = json!([chars["1002"]["name"], chars["1105"]["name"]]);
    let rev = text(&d["revision"])?;
    if !hash(rev, 40) {
        return Err(Invalid("无效资料版本"));
    }
    let folder = root.join("dossier-cache");
    for (name, prefix, group) in [
        ("dossier", "", "characters"),
        ("coneArt", "cones-", "cones"),
    ] {
        let index = cached(&folder.join(format!("{prefix}{rev}.json")));
        let rows = object(&d[group])?;
        let mut effects = 0;
        let mut count = 0;
        let mut bytes = 0u64;
        for (id, v) in rows {
            if v["portrait"].is_null() {
                continue;
            }
            let row = &index["items"][id];
            if prefix.is_empty() {
                effects += 6;
            }
            if image(&folder, &v["portrait"], "webp")
                && (prefix.is_empty() || image(&folder, &v["thumbnail"], "webp"))
            {
                count += 1;
                bytes = bytes.saturating_add(row["bytes"].as_u64().unwrap_or_default());
            }
        }
        result[name] = json!({"revision":rev,"count":count,"total":rows.len(),"bytes":bytes});
        if prefix.is_empty() {
            result[name]["effects"] = effects.into();
        }
    }
    let folder = root.join("avatar-cache");
    let state = cached(&folder.join("index.json"));
    let mut missing = vec![];
    let mut unique = BTreeSet::new();
    for id in chars.keys() {
        let row = &state["items"][id];
        if row["url"].as_str().is_some_and(avatar_url) && image(&folder, &row["sha256"], "png") {
            unique.insert(text(&row["sha256"])?);
        } else {
            missing.push(id);
        }
    }
    result["avatars"] = json!({"count":chars.len()-missing.len(),"images":unique.len(),"total":chars.len(),"updated_at":state["updated_at"],"directory":state["directory"],"missing":missing});
    Ok(result)
}
