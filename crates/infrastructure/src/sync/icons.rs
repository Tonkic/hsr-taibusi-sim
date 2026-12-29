use super::*;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;
const BAD: Error = Invalid("官方目录不完整");
fn page(r: &Value) -> Result<String> {
    let v = &r["entry_page_id"];
    let s = v
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string());
    if !(1..=10).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BAD);
    }
    Ok(s)
}
fn directory(get: &dyn Fetch, enemy: bool) -> Result<Vec<Value>> {
    let mut rows = vec![];
    let mut ids = BTreeSet::new();
    let mut expected = None;
    for n in 1..=17 {
        let data = get.directory(enemy, n)?;
        let total = data["total"]
            .as_u64()
            .or_else(|| data["total"].as_str()?.parse().ok())
            .filter(|t| (1..=500).contains(t))
            .ok_or(BAD)? as usize;
        if expected.replace(total).is_some_and(|t| t != total) {
            return Err(BAD);
        }
        let batch = list(&data["list"])?;
        if batch.is_empty() || batch.len() > 30 {
            return Err(BAD);
        }
        for r in batch {
            if !ids.insert(page(r)?) {
                return Err(BAD);
            }
            rows.push(r.clone());
        }
        if rows.len() == total {
            return Ok(rows);
        }
    }
    Err(BAD)
}
fn target(c: &Value, rows: &[Value], defs: &Value) -> Option<Value> {
    let name = c["name"].as_str()?;
    if name == "{NICKNAME}" {
        return None;
    }
    let path = defs["paths"][c["path"].as_str()?].as_str()?;
    let elem = &defs["elements"][c["element"].as_str()?][0];
    if !elem.is_string() {
        return None;
    }
    let names = [
        name.to_owned(),
        format!("{name} - {path}"),
        format!("{name}•{path}"),
    ];
    let mut hits = rows.iter().filter(|r| {
        let f = &r["filter_values"];
        r["name"]
            .as_str()
            .is_some_and(|n| names.iter().any(|s| s == n.trim()))
            && f["character_paths"]["values"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == path))
            && f["character_combat_type"]["values"]
                .as_array()
                .is_some_and(|a| a.contains(elem))
    });
    let row = hits.next()?;
    let url = row["icon_url"].as_str()?;
    if hits.next().is_some() || !release::avatar_url(url) || !url.ends_with(".png") {
        return None;
    }
    Some(json!({"url":url,"page":page(row).ok()?}))
}
fn valid(url: &str, enemy: bool) -> bool {
    release::avatar_url(url)
        || enemy
            && url
                .strip_prefix("https://static.nanoka.cc/assets/hsr/monstermiddleicon/Monster_")
                .and_then(|v| v.strip_suffix(".webp"))
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}
fn previous(folder: &Path, old: &Value, enemy: bool) -> Map<String, Value> {
    old["items"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, r)| {
            r["url"].as_str().is_some_and(|s| valid(s, enemy))
                && release::image(folder, &r["sha256"], "png")
        })
        .map(|(k, r)| (k.clone(), r.clone()))
        .collect()
}
fn refresh(
    folder: &Path,
    get: &dyn Fetch,
    mut old: Map<String, Value>,
    targets: Map<String, Value>,
    enemy: bool,
) -> Result<(Value, Vec<String>)> {
    let mut cache = BTreeMap::new();
    let mut failed = vec![];
    let count = targets.len();
    for (id, mut row) in targets {
        let url = text(&row["url"])?;
        if !valid(url, enemy) {
            return Err(BAD);
        }
        let token = cache.entry(url.to_owned()).or_insert_with(|| {
            get.get(url, artwork::LIMIT)
                .and_then(|b| artwork::icon(b, enemy))
                .and_then(|b| artwork::store(folder, &b, "png"))
                .ok()
        });
        if let Some(token) = token {
            row["sha256"] = json!(token);
            old.insert(id, row);
        } else {
            failed.push(id);
        }
    }
    if failed.len() == count && (!enemy || count > 0) {
        return Err(Invalid("未能获取头像，已保留原缓存。请检查网络后重试。"));
    }
    Ok((Value::Object(old), failed))
}
pub(super) fn avatars(root: &Path, p: &Value, get: &dyn Fetch) -> Result<Value> {
    let db = release::open(root, text(&p["active"])?)?;
    let d = db.directory(root)?;
    let chars = object(&d["characters"])?;
    let folder = root.join("avatar-cache");
    let dest = folder.join("index.json");
    let old = previous(&folder, &release::cached(&dest), false);
    let defaults: Value = serde_json::from_slice(include_bytes!("../../../../ui/wiki-icons.json"))?;
    let defs: Value = serde_json::from_slice(include_bytes!("../../../../ui/definitions.json"))?;
    let rows = directory(get, false).unwrap_or_default();
    let mut matched = 0;
    let mut targets = Map::new();
    for (id, c) in chars {
        if let Some(t) = target(c, &rows, &defs) {
            matched += 1;
            targets.insert(id.clone(), t);
        } else if let Some(r) = old.get(id) {
            targets.insert(id.clone(), r.clone());
        } else if let Some(url) = defaults.get(id) {
            targets.insert(id.clone(), json!({"url":url}));
        }
    }
    let note = if rows.is_empty() {
        "未刷新目录，使用已核对映射".into()
    } else {
        format!("实时目录匹配 {matched} 个 ID，其余沿用已核对映射")
    };
    let (items, failed) = refresh(&folder, get, old, targets, false)?;
    get.checkpoint()?;
    if pointer(root)? != *p {
        return Err(Invalid("同步期间版本发生变化，未启用资料"));
    }
    write(
        &dest,
        &encode(&json!({"items":items,"directory":note,"updated_at":center::now()})),
        true,
    )?;
    let mut state = status(root, true)?["avatars"].take();
    state["failed"] = json!(failed);
    Ok(state)
}
fn key(s: &str) -> String {
    s.nfkc()
        .filter(|c| !c.is_whitespace() && !"·•「」".contains(*c))
        .collect()
}
pub(super) fn enemies(root: &Path, get: &dyn Fetch) -> Result<Value> {
    let folder = root.join("avatar-cache");
    let dest = root.join("endgame/enemy-icons.json");
    let archive: Value = serde_json::from_slice(&read(&root.join("endgame/endgame.json"), MAX)?)?;
    let prev = release::cached(&dest);
    let old = previous(&folder, &prev, true);
    let mut names: BTreeMap<&str, BTreeSet<Option<&str>>> = BTreeMap::new();
    for m in object(&archive["monsters"])?.values() {
        names
            .entry(text(&m["name"])?)
            .or_default()
            .insert(m["icon"].as_str());
    }
    let rows = directory(get, true).unwrap_or_default();
    let mut targets = Map::new();
    for (&name, icons) in &names {
        let k = key(name);
        let mut hits = rows
            .iter()
            .filter(|r| r["name"].as_str().is_some_and(|s| key(s) == k));
        let prior = &prev["items"][name];
        let t = if let Some(row) = hits.next().filter(|r| {
            hits.next().is_none() && r["icon_url"].as_str().is_some_and(release::avatar_url)
        }) {
            json!({"url":row["icon_url"],"page":page(row)?,"source":"HoYoWiki"})
        } else if prior["source"] == "HoYoWiki"
            && prior["url"].as_str().is_some_and(release::avatar_url)
        {
            prior.clone()
        } else {
            let Some(file) = icons
                .first()
                .copied()
                .flatten()
                .filter(|_| icons.len() == 1)
                .and_then(|s| s.strip_prefix("SpriteOutput/MonsterFigure/"))
                .and_then(|s| s.strip_suffix(".png"))
            else {
                continue;
            };
            let url = format!("https://static.nanoka.cc/assets/hsr/monstermiddleicon/{file}.webp");
            if !valid(&url, true) {
                continue;
            }
            json!({"url":url,"source":"Nanoka"})
        };
        targets.insert(name.into(), t);
    }
    let (items, failed) = refresh(&folder, get, old, targets, true)?;
    get.checkpoint()?;
    let missing = names
        .keys()
        .filter(|k| items.get(**k).is_none())
        .collect::<Vec<_>>();
    write(
        &dest,
        &encode(&json!({"items":items,"updated":center::now()})),
        true,
    )?;
    Ok(
        json!({"matched":names.len()-missing.len(),"total":names.len(),"failed":failed,"missing":missing,"directory":!rows.is_empty()}),
    )
}
#[test]
fn unique_official_mapping() {
    let defs = json!({"paths":{"Rogue":"巡猎"},"elements":{"Wind":["风"]}});
    let r = json!({"name":"丹恒","entry_page_id":8,"icon_url":"https://act-upload.hoyoverse.com/wiki/image.png","filter_values":{"character_paths":{"values":["巡猎"]},"character_combat_type":{"values":["风"]}}});
    let c = json!({"name":"丹恒","path":"Rogue","element":"Wind"});
    assert_eq!(
        target(&c, std::slice::from_ref(&r), &defs).unwrap()["page"],
        "8"
    );
    assert!(target(&c, &[r.clone(), r], &defs).is_none());
    assert!(!valid("https://example.org/x.webp", true));
    assert_eq!(key("自动机兵「战犬」"), key("自动机兵•战犬"));
}
