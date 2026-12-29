//! Checked metadata is retained in memory until stage. Remote paths never come from HTTP input.
use super::*;
use release::hash;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
pub(super) const STAR: &str = "Mar-7th/StarRailRes";
const REPOS: [(&str, &str); 2] = [
    ("starrailres", STAR),
    ("fribbels", "fribbels/hsr-optimizer"),
];
const LIMIT: u64 = 16 * 1024 * 1024;
type Files = BTreeMap<String, Vec<u8>>;
pub(super) struct Checked {
    pub report: Value,
    pub heads: Value,
    pub local: Value,
    pub files: Files,
}
impl Checked {
    pub fn eligible(&self) -> bool {
        self.report["errors"] == json!({})
            && (self.report["active"] == "builtin"
                || self.report["changed"] != json!([])
                || self.report["rules_changed"] != json!([]))
    }
}
fn token(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|x| hash(x, 40))
        .ok_or(Invalid("Invalid Git object ID"))
}
pub(super) fn head(get: &dyn Fetch, repo: &str, rev: &str) -> Result<Value> {
    if !REPOS.iter().any(|x| x.1 == repo) || rev != "HEAD" && !hash(rev, 40) {
        return Err(Invalid("未知来源版本"));
    }
    let v: Value = serde_json::from_slice(&get.get(
        &format!("https://api.github.com/repos/{repo}/commits/{rev}"),
        LIMIT,
    )?)?;
    let sha = token(&v["sha"])?;
    if rev != "HEAD" && sha != rev {
        return Err(Invalid("来源版本已变"));
    }
    Ok(
        json!({"repository":repo,"sha":sha,"tree":token(&v["commit"]["tree"]["sha"])?,"commit_time":text(&v["commit"]["committer"]["date"])?}),
    )
}
fn repository(head: &Value) -> Result<&str> {
    let repo = text(&head["repository"])?;
    if !REPOS.iter().any(|x| x.1 == repo) {
        return Err(Invalid("未知资料来源"));
    }
    Ok(repo)
}
pub(super) fn tree(get: &dyn Fetch, h: &Value) -> Result<BTreeMap<String, String>> {
    let repo = repository(h)?;
    let id = token(&h["tree"])?;
    let v: Value = serde_json::from_slice(&get.get(
        &format!("https://api.github.com/repos/{repo}/git/trees/{id}?recursive=1"),
        LIMIT,
    )?)?;
    if v["sha"] != id || v["truncated"] != false {
        return Err(Invalid("Git 目录不完整"));
    }
    let mut out = BTreeMap::new();
    for row in list(&v["tree"])? {
        if row["type"] == "blob"
            && out
                .insert(
                    text(&row["path"])?.to_string(),
                    token(&row["sha"])?.to_string(),
                )
                .is_some()
        {
            return Err(Invalid("Git 文件重复"));
        }
    }
    Ok(out)
}
pub(super) fn blob(
    get: &dyn Fetch,
    h: &Value,
    path: &str,
    id: &str,
    cache: Option<&Path>,
) -> Result<Vec<u8>> {
    if !hash(id, 40)
        || path.split('/').any(|s| {
            s.is_empty()
                || s == "."
                || s == ".."
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
    {
        return Err(Invalid("无效 Git 文件"));
    }
    let cache = cache.map(|p| p.join(id));
    let hit = cache.as_ref().is_some_and(|p| p.is_file());
    let raw = if hit {
        read(cache.as_ref().unwrap(), LIMIT)?
    } else {
        let repo = repository(h)?;
        let rev = token(&h["sha"])?;
        get.get(
            &format!("https://raw.githubusercontent.com/{repo}/{rev}/{path}"),
            LIMIT,
        )
        .or_else(|_| {
            get.get(
                &format!("https://cdn.jsdelivr.net/gh/{repo}@{rev}/{path}"),
                LIMIT,
            )
        })?
    };
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", raw.len()));
    hasher.update(&raw);
    if format!("{:x}", hasher.finalize()) != id {
        return Err(Invalid("Git blob mismatch"));
    }
    if let Some(file) = cache.filter(|_| !hit) {
        write(&file, &raw, false)?;
    }
    Ok(raw)
}
fn local_source(source: &Path) -> Result<(Value, Files)> {
    let dir = source.join("data/hsr/relic_database");
    let raw = read(&dir.join("manifest.json"), MAX)?;
    let m: Value = serde_json::from_slice(&raw)?;
    let mut files = Files::new();
    let mut hashes = json!({});
    let mut algorithms = json!({});
    for name in [
        "catalog.json",
        "character_promotions.json",
        "fribbels_set_ids.json",
        "nanoka_relicset.json",
        "relic_main_affixes.json",
        "relic_sub_affixes.json",
        "relic_sets.json",
        "relics.json",
        YAML,
    ] {
        let path = if name == YAML {
            source.join("game_packs/hsr/relic_scoring").join(name)
        } else {
            dir.join(name)
        };
        let mut it = object(&m["files"])?
            .iter()
            .filter(|(k, _)| k.rsplit(['/', '\\']).next() == Some(name));
        let expected = text(it.next().ok_or(Invalid("缺少来源摘要"))?.1)?;
        if it.next().is_some() {
            return Err(Invalid("来源文件重复"));
        }
        let bytes = checked(read(&path, MAX)?, expected)?;
        hashes[name] = expected.into();
        files.insert(name.to_string(), bytes);
    }
    if serde_json::from_slice::<Value>(&files["catalog.json"])?["sources"] != m["sources"]
        || hashes["nanoka_relicset.json"] != m["sources"]["nanoka"]["sha256"]
    {
        return Err(Invalid("PlaySage manifest/catalog mismatch"));
    }
    for name in [
        "scoring.py",
        "config.py",
        "fribbels.py",
        "constants.py",
        "evaluator.py",
        "reliquary.py",
    ] {
        algorithms[name] = digest(&read(
            &source.join("src/playsage_hsr_relics").join(name),
            LIMIT,
        )?)
        .into();
    }
    Ok((
        json!({"manifest":digest(&raw),"updated_at":text(&m["updated_at"])?,"sources":m["sources"],"algorithms":algorithms,"files":hashes}),
        files,
    ))
}
pub(super) fn versions(get: &dyn Fetch) -> Result<Value> {
    let error = || Invalid("Nanoka 版本清单无效");
    let v: Value =
        serde_json::from_slice(&get.get("https://static.nanoka.cc/manifest.json", LIMIT)?)?;
    let meta = &v["hsr"];
    let mut versions = json!({});
    for key in ["live", "latest"] {
        let s = meta[key].as_str().ok_or_else(error)?;
        if !(2..=4).contains(&s.split('.').count())
            || !s
                .split('.')
                .all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_digit()))
            || !list(&meta["available"])?.contains(&meta[key])
        {
            return Err(error());
        }
        versions[key] = s.into();
    }
    Ok(versions)
}
fn nano(get: &dyn Fetch, channel: &str) -> Result<(Value, Vec<u8>, Value)> {
    let versions = versions(get)?;
    let version = text(&versions[channel])?;
    let url = format!("https://static.nanoka.cc/hsr/{version}/relicset.json");
    let raw = get.get(&url, LIMIT)?;
    nanoka(&raw)?;
    Ok((
        json!({"page":"https://hsr.nanoka.cc/relic","url":url,"version":version,"sha256":digest(&raw)}),
        raw,
        versions,
    ))
}
pub(super) fn inspect(
    get: &dyn Fetch,
    source: &Path,
    db: &Catalog,
    channel: &str,
) -> Result<Checked> {
    if !matches!(channel, "live" | "latest" | "playsage") {
        return Err(Invalid("未知 Nanoka 渠道"));
    }
    get.before_sources()?;
    let lock = db.manifest();
    let old = &lock["playsage"];
    let mut errors = json!({});
    let mut heads = json!({});
    let mut upstream = json!({});
    let mut changed = vec![];
    let mut rules = vec![];
    let (local, mut files) = local_source(source).unwrap_or_else(|e| {
        errors["playsage"] = e.to_string().into();
        (json!({}), Files::new())
    });
    for (name, repo) in REPOS {
        match head(get, repo, "HEAD") {
            Err(e) => errors[name] = e.to_string().into(),
            Ok(h) => {
                let previous = if name == "starrailres" && !lock["expansion"].is_null() {
                    &lock["expansion"]
                } else {
                    &lock["sources"][name]["sha"]
                };
                if h["sha"] != *previous {
                    changed.push(name);
                }
                upstream[name] = h["sha"].clone();
                heads[name] = h;
            }
        }
    }
    if !local["manifest"].is_null()
        && local["manifest"]
            != *old
                .get("manifest")
                .unwrap_or(&lock["inputs"]["manifest.json"])
    {
        changed.push("playsage");
    }
    if !old.is_null() {
        for k in [
            "scoring.py",
            "config.py",
            "fribbels.py",
            "constants.py",
            "evaluator.py",
            "reliquary.py",
        ] {
            if !local["algorithms"][k].is_null() && old["algorithms"][k] != local["algorithms"][k] {
                rules.push(k);
            }
        }
    }
    let mut available = json!({});
    let mut meta = Value::Null;
    if channel == "playsage" {
        meta = local["sources"]["nanoka"].clone();
    } else {
        match nano(get, channel) {
            Ok((m, raw, a)) => {
                meta = m;
                available = a;
                files.insert("nanoka_relicset.json".into(), raw);
            }
            Err(e) => errors["nanoka"] = e.to_string().into(),
        }
    }
    if !meta.is_null() && meta != lock["sources"]["nanoka"] {
        changed.push("nanoka");
    }
    let active = if lock["schema"] == 1 {
        "builtin"
    } else {
        db.fingerprint()
    };
    let report = json!({"active":active,"upstream":upstream,"changed":changed,"playsage":local["updated_at"],"nanoka":meta,"channel":channel,"available":available,"rules_changed":rules,"rules_baseline":old.is_null(),"errors":errors});
    Ok(Checked {
        report,
        heads,
        local,
        files,
    })
}
