use super::*;

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
fn index(db: &Catalog, root: &Path, card: bool) -> Option<Value> {
    let source = &db.manifest()["sources"]["starrailres"];
    let rev = source["sha"].as_str()?;
    if db.manifest()["schema"] != 2
        || !hex(rev, 40)
        || source["repository"] != "Mar-7th/StarRailRes"
        || !source["tree"].is_string()
    {
        return None;
    }
    let prefix = if card { "cones-" } else { "" };
    let bytes = file(
        root,
        &format!("dossier-cache/{prefix}{rev}.json"),
        8 * 1024 * 1024,
    )?;
    let mut doc: Value = serde_json::from_slice(&bytes).ok()?;
    if doc["schema"] != 1
        || doc["repository"] != source["repository"]
        || doc["tree"] != source["tree"]
        || doc["revision"] != rev
    {
        return None;
    }
    let items = doc.get_mut("items")?.as_object_mut()?;
    items.retain(|id, row| {
        let (kind, name) = if card {
            (
                "light_cone",
                db.equipment().light_cones.get(id).map(|c| &c.name),
            )
        } else {
            (
                "character",
                id.clone()
                    .try_into()
                    .ok()
                    .and_then(|key| db.character(&key).ok())
                    .map(|c| &c.name),
            )
        };
        name.is_some_and(|s| row["name"] == s.as_str())
            && row["file"] == format!("image/{kind}_portrait/{id}.png")
    });
    Some(doc["items"].take())
}
fn wiki_url(url: &str) -> bool {
    let Some(path) = [
        "https://act-upload.mihoyo.com/sr-wiki/",
        "https://uploadstatic.mihoyo.com/sr-wiki/",
    ]
    .iter()
    .find_map(|base| url.strip_prefix(base))
    .and_then(|s| s.strip_suffix(".png")) else {
        return false;
    };
    path.split('/').count() == 5
        && path.split('/').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
}
fn relics(db: &Catalog, root: &Path) -> Option<Value> {
    let bytes = file(root, "relic-cache/index.json", 2 * 1024 * 1024)?;
    let mut wiki: Value = serde_json::from_slice(&bytes).ok()?;
    if wiki["source"] != "MiHoYoSRWiki" || wiki["release"] != db.fingerprint() {
        return None;
    }
    let labels: std::collections::HashSet<_> = db.relic_labels().collect();
    wiki.get_mut("items")?.as_object_mut()?.retain(|key, row| {
        let Some((id, slot)) = key.split_once(':') else {
            return false;
        };
        db.equipment()
            .sets
            .get(id)
            .is_some_and(|s| row["set"] == s.name_zh)
            && row["slot"] == slot
            && row["name"]
                .as_str()
                .is_some_and(|name| labels.contains(&(id, slot, name)))
            && row["page"]
                .as_u64()
                .is_some_and(|v| (1..=9_007_199_254_740_991).contains(&v))
            && row["url"].as_str().is_some_and(wiki_url)
            && row["sha256"].as_str().is_some_and(|s| hex(s, 64))
    });
    Some(wiki["items"].take())
}
fn relic(db: &Catalog, root: &Path, name: &str) -> Option<Vec<u8>> {
    let hash = name.strip_suffix(".png")?;
    if !hex(hash, 64)
        || !relics(db, root)?
            .as_object()?
            .values()
            .any(|r| r["sha256"] == hash)
    {
        return None;
    }
    let bytes = file(root, &format!("relic-cache/{name}"), 2 * 1024 * 1024)?;
    (bytes.starts_with(b"\x89PNG\r\n\x1a\n") && format!("{:x}", Sha256::digest(&bytes)) == hash)
        .then_some(bytes)
}
fn overlay(db: &Catalog, root: &Path, doc: &mut Value) {
    if let Some(items) = relics(db, root) {
        for set in doc["sets"].as_array_mut().into_iter().flatten() {
            let id = set["id"].as_str().unwrap_or_default().to_owned();
            for p in set["pieces"].as_array_mut().into_iter().flatten() {
                let row = &items[format!("{id}:{}", p["slot"].as_str().unwrap_or_default())];
                if row.is_object() && row["name"] == p["name"] {
                    p["art"] = row["sha256"].clone();
                }
            }
        }
    }
    for (key, card) in [("characters", false), ("cones", true)] {
        let Some(items) = index(db, root, card) else {
            continue;
        };
        for entry in doc[key].as_array_mut().into_iter().flatten() {
            let Some(id) = entry["id"].as_str().map(str::to_owned) else {
                continue;
            };
            let row = &items[&id];
            for (dest, src) in [("art", "sha256"), ("thumb", "thumbnail")] {
                if (card || dest == "art") && row[src].as_str().is_some_and(|s| hex(s, 64)) {
                    entry[dest] = row[src].clone();
                }
            }
            if !card {
                for soul in entry["souls"].as_array_mut().into_iter().flatten() {
                    let Some(rank) = soul["rank"].as_u64() else {
                        continue;
                    };
                    let text = &row["effects"][format!("{id}{rank:02}")];
                    if text.as_str().is_some_and(|s| {
                        (1..=4000).contains(&s.trim().chars().count()) && !s.contains('#')
                    }) {
                        soul["description"] = text.clone();
                    }
                }
            }
        }
    }
}
fn image(db: &Catalog, root: &Path, path: &str) -> Option<Vec<u8>> {
    let name = path.strip_prefix("/dossier/")?;
    let hash = name.strip_suffix(".webp")?;
    let bytes = if matches!(hash, "sky" | "deck" | "dossier-icons") {
        file(root, &format!("dossier-cache/{name}"), 2 * 1024 * 1024)?
    } else {
        if !hex(hash, 64)
            || ![false, true].into_iter().any(|card| {
                index(db, root, card).is_some_and(|items| {
                    items.as_object().is_some_and(|map| {
                        map.values()
                            .any(|r| r["sha256"] == hash || (card && r["thumbnail"] == hash))
                    })
                })
            })
        {
            return None;
        }
        let bytes = file(root, &format!("dossier-cache/{name}"), 2 * 1024 * 1024)?;
        if format!("{:x}", Sha256::digest(&bytes)) != hash {
            return None;
        }
        bytes
    };
    (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")).then_some(bytes)
}
pub(crate) fn dossier(db: &Catalog, root: &Path, path: &str) -> Response<Full<Bytes>> {
    if path == "/dossier/index.json" {
        let Ok(mut doc) = db.library(root) else {
            return error(StatusCode::SERVICE_UNAVAILABLE);
        };
        overlay(db, root, &mut doc);
        return response(StatusCode::OK, doc);
    }
    if let Some(name) = path.strip_prefix("/dossier/relic/") {
        return match relic(db, root, name) {
            Some(bytes) => resource("image/png", bytes.into()),
            None => error(StatusCode::NOT_FOUND),
        };
    }
    match image(db, root, path) {
        Some(bytes) => resource("image/webp", bytes.into()),
        None => error(StatusCode::NOT_FOUND),
    }
}
