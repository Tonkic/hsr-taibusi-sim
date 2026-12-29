use super::*;
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};
const BAD: Error = Invalid("资料与快照不一致或星魂说明无效");
fn expand(
    s: &str,
    re: &Regex,
    sub: impl Fn(&regex::Captures<'_>) -> Result<String>,
) -> Result<String> {
    let mut out = String::new();
    let mut start = 0;
    for m in re.captures_iter(s) {
        let hit = m.get(0).unwrap();
        out.push_str(&s[start..hit.start()]);
        out.push_str(&sub(&m)?);
        start = hit.end();
        if out.len() > 16000 {
            return Err(BAD);
        }
    }
    out.push_str(&s[start..]);
    Ok(out)
}
fn description(raw: &str, skills: &Value) -> Result<String> {
    static SERIES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"#\{series_ref_skill_desc:UIText_SeriesSkillDescFormat,([0-9]+),([0-9]+)\}")
            .unwrap()
    });
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#([0-9]+)\[i\](%?)").unwrap());
    let index = |v: &str| {
        v.parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .ok_or(BAD)
    };
    let s = expand(raw, &SERIES, |m| {
        let skill = &skills[&m[1]];
        let row = list(&skill["params"])?.get(index(&m[2])?).ok_or(BAD)?;
        expand(text(&skill["desc"])?, &NUM, |n| {
            let v = row[index(&n[1])?].as_f64().ok_or(BAD)?;
            let mut s = v.abs().to_string();
            if &n[2] == "%" {
                let pos = s.find('.').unwrap_or(s.len()) + 2;
                s.retain(|c| c != '.');
                if pos < s.len() {
                    s.insert(pos, '.');
                } else {
                    while s.len() < pos {
                        s.push('0');
                    }
                }
            }
            let s = s.trim_start_matches('0');
            Ok(format!(
                "{}{}{}{}",
                if v < 0. { "-" } else { "" },
                if s.is_empty() || s.starts_with('.') {
                    "0"
                } else {
                    ""
                },
                s,
                &n[2]
            ))
        })
    })?;
    let s = s.trim();
    if !(1..=4000).contains(&s.chars().count()) || s.contains(['#', '{', '}', '<', '>']) {
        return Err(BAD);
    }
    Ok(s.into())
}
fn effects(id: &str, t: &Value, ranks: &Value, skills: &Value) -> Result<Value> {
    let mut result = json!({});
    let mut levels = BTreeSet::new();
    for v in list(&t["characters"][id]["ranks"])? {
        let k = text(v)?;
        if k.len() != id.len() + 2 || !k.starts_with(id) {
            continue;
        }
        let row = &ranks[k];
        if ["id", "name", "rank", "level_up_skills"]
            .iter()
            .any(|f| row[*f] != t["character_ranks"][k][*f])
        {
            return Err(BAD);
        }
        levels.insert(row["rank"].as_u64().ok_or(BAD)?);
        result[k] = description(text(&row["desc"])?, skills)?.into();
    }
    if levels.into_iter().ne(1..=6) || object(&result)?.len() != 6 {
        return Err(BAD);
    }
    Ok(result)
}
pub(super) fn sync(root: &Path, p: &Value, get: &dyn Fetch, card: bool) -> Result<Value> {
    let active = text(&p["active"])?;
    let db = release::open(root, active)?;
    let lock = db.manifest();
    let h = &lock["sources"]["starrailres"];
    let rev = text(lock.get("expansion").unwrap_or(&h["sha"]))?;
    if h["repository"] != sources::STAR || !release::hash(rev, 40) {
        return Err(BAD);
    }
    let head = if h["sha"] == rev && h["tree"].is_string() {
        h.clone()
    } else {
        sources::head(get, sources::STAR, rev)?
    };
    let tree = sources::tree(get, &head)?;
    let fetch = |path: &str| sources::blob(get, &head, path, tree.get(path).ok_or(BAD)?, None);
    let table = |name: &str| -> Result<Value> {
        Ok(serde_json::from_slice(&fetch(&format!(
            "index_new/cn/{name}.json"
        ))?)?)
    };
    let (name, prefix, kind, fields) = if card {
        (
            "light_cones",
            "cones-",
            "light_cone",
            &["id", "name", "path", "rarity"][..],
        )
    } else {
        (
            "characters",
            "",
            "character",
            &["id", "name", "path", "element", "ranks"][..],
        )
    };
    let source = table(name)?;
    let (ranks, skills) = if card {
        (Value::Null, Value::Null)
    } else {
        (table("character_ranks")?, table("character_skills")?)
    };
    let t = db.raw(&release::dir(root, active))?;
    let folder = root.join("dossier-cache");
    let path = folder.join(format!("{prefix}{rev}.json"));
    let old = release::cached(&path);
    let mut items = json!({});
    for (id, meta) in object(&t[name])? {
        let file = format!("image/{kind}_portrait/{id}.png");
        let r = &source[id];
        if id.len() != if card { 5 } else { 4 }
            || !id.bytes().all(|b| b.is_ascii_digit())
            || r["portrait"] != file
            || fields.iter().any(|f| r[*f] != meta[*f])
        {
            return Err(BAD);
        }
        let mut row = json!({"name":meta["name"],"file":file,"blob":tree.get(&file).ok_or(BAD)?});
        if !card {
            row["effects"] = effects(id, &t, &ranks, &skills)?;
        }
        let cached = &old["items"][id];
        if old["schema"] == 1
            && old["revision"] == rev
            && cached["blob"] == row["blob"]
            && cached["name"] == row["name"]
            && cached["bytes"].as_u64().is_some_and(|b| b > 0)
            && release::image(&folder, &cached["sha256"], "webp")
            && (!card || release::image(&folder, &cached["thumbnail"], "webp"))
        {
            for k in ["sha256", "bytes"] {
                row[k] = cached[k].clone();
            }
            if card {
                row["thumbnail"] = cached["thumbnail"].clone();
            }
        } else {
            artwork::portrait(&folder, &fetch(&file)?, card, &mut row)?;
        }
        items[id] = row;
    }
    let data = encode(
        &json!({"schema":1,"revision":rev,"repository":sources::STAR,"tree":head["tree"],"items":items,"updated_at":center::now()}),
    );
    if data.len() > 8 * 1024 * 1024 || pointer(root)? != *p {
        return Err(Invalid("同步期间版本发生变化，未启用资料"));
    }
    get.checkpoint()?;
    write(&path, &data, true)?;
    Ok(status(root, true)?[if card { "coneArt" } else { "dossier" }].take())
}
#[test]
fn literal_rank_parameters() {
    let raw = "技能：#{series_ref_skill_desc:UIText_SeriesSkillDescFormat,151129,2}";
    let skills = json!({"151129":{"desc":"提高#3[i]%，无视#2[i]%。","params":[[],[0,0.6,0.2]]}});
    assert_eq!(
        description(raw, &skills).unwrap(),
        "技能：提高20%，无视60%。"
    );
    for bad in ["#1[i]", "", "<html>", &raw.replace(",2}", ",3}")] {
        assert!(description(bad, &skills).is_err());
    }
}
