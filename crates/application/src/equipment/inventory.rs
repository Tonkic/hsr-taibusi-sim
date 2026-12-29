//! Normalize only approved build fields. Physical identity is the retained array index,
//! never a template id, an account field, or the original archiver UID.
use super::{build::*, *};
use serde_json::{json, Value};
use std::collections::BTreeMap;
const SKILLS: [&str; 4] = ["basic", "skill", "ult", "talent"];
pub fn baseline(db: &dyn BuildSource, id: &str) -> Result<Value> {
    let ([basic, skill, ult, talent], _) = db.training(id).ok_or(Invalid::Definition)?;
    Ok(
        json!({"id":id,"training":"max","level":80,"ascension":6,"equipment_mode":"static","levels":{"basic":basic,"skill":skill,"ult":ult,"talent":talent},"relics":[]}),
    )
}
fn record(db: &dyn BuildSource, id: &str, row: &Value, raw: bool) -> Result<Value> {
    let mut spec = json!({"traces":{},"levels":{}});
    if let Some(level) = row.get("level") {
        spec["level"] = level.clone();
        spec["ascension"] = row[if raw { "promotion" } else { "ascension" }].clone();
        growth(&spec)?;
    }
    let rank = if raw { "rank" } else { "eidolon" };
    if row.get(rank).is_some() {
        let n = integer(row, rank, 0)?;
        if n > 6 {
            return Err(Invalid::Definition);
        }
        spec["eidolon"] = json!(n);
    }
    if raw {
        let c = db.definition(id).ok_or(Invalid::Definition)?;
        let mut points = BTreeMap::new();
        for point in list(row, "skillTreeList")? {
            let n = integer(point, "level", 0)?;
            if n > 20 {
                return Err(Invalid::Definition);
            }
            let k = key(&point["pointId"])?;
            if c.skill_trees.contains(&k) {
                points.insert(k, n);
            }
        }
        for (k, n) in points {
            if n > 0 {
                spec["traces"][&k] = json!(n);
                if let Some(i) = ["Point01", "Point02", "Point03", "Point04"]
                    .iter()
                    .position(|s| Some(*s) == db.anchor(&k))
                {
                    spec["levels"][SKILLS[i]] = json!(n);
                }
            }
        }
    } else {
        for k in ["skills", "traces"] {
            if row.get(k).is_some_and(|x| !x.is_object()) {
                return Err(Invalid::Definition);
            }
        }
        for k in SKILLS {
            if let Some(n) = row["skills"].get(k) {
                if !n.as_u64().is_some_and(|i| (1..=20).contains(&i)) {
                    return Err(Invalid::Definition);
                }
                spec["levels"][k] = n.clone();
            }
        }
        for (prefix, len) in [("stat", 10), ("ability", 3)] {
            for n in 1..=len {
                let k = format!("{prefix}_{n}");
                if row["traces"][&k] == true {
                    spec["traces"][k] = json!(true);
                }
            }
        }
    }
    Ok(spec)
}
pub fn normalize_cone(t: &EquipmentTables, v: &Value) -> Result<Value> {
    let id = key(&v["id"])?;
    let (level, g) = growth(v)?;
    let rank = integer(v, "rank", 1)?;
    if !(1..=5).contains(&rank) || !t.light_cone_promotions.contains_key(&id) {
        return Err(Invalid::Cone);
    }
    Ok(json!({"id":id,"level":level,"ascension":g.ascension(),"rank":rank}))
}
fn cone(t: &EquipmentTables, v: &Value, raw: bool) -> Result<Value> {
    let id = &v[if raw { "tid" } else { "id" }];
    let level = integer(v, "level", 1)?;
    let rank = integer(v, if raw { "rank" } else { "superimposition" }, 1)?;
    let a = &v[if raw { "promotion" } else { "ascension" }];
    normalize_cone(t, &json!({"id":id,"level":level,"ascension":a,"rank":rank}))
}
fn raw_relic(row: &Value) -> Result<Value> {
    let mut subs = vec![];
    for entry in list(row, "subAffixList")? {
        subs.push(json!({"id":key(&entry["affixId"])?,"count":entry["cnt"],"step":integer(entry,"step",0)?}));
    }
    Ok(
        json!({"id":key(&row["tid"])?,"main":key(&row["mainAffixId"])?,"level":integer(row,"level",0)?,"subs":subs}),
    )
}
type Templates = BTreeMap<(String, Slot, u8, Stat), (String, String)>;
fn templates(t: &EquipmentTables) -> Templates {
    let mut map = Templates::new();
    for (id, m) in &t.relics {
        if let Some(g) = t.relic_main_affixes.get(&m.main_affix_id) {
            for (k, r) in &g.affixes {
                map.entry((m.set_id.clone(), m.slot, m.rarity, r.property))
                    .or_insert_with(|| (id.clone(), k.clone()));
            }
        }
    }
    map
}
fn scan(
    t: &EquipmentTables,
    map: &Templates,
    row: &Value,
    exact: bool,
    future: bool,
) -> Result<Value> {
    let slot = Slot::scan(row["slot"].as_str().ok_or(Invalid::Slot)?).ok_or(Invalid::Slot)?;
    let mut label = row["mainstat"].as_str().ok_or(Invalid::Affix)?.to_owned();
    if !matches!(slot, Slot::Head | Slot::Hand) && matches!(label.as_str(), "HP" | "ATK" | "DEF") {
        label.push('_');
    }
    let main = Stat::scan(&label, false).ok_or(Invalid::Affix)?;
    let (id, k) = map
        .get(&(key(&row["set_id"])?, slot, integer(row, "rarity", 0)?, main))
        .ok_or(Invalid::Definition)?;
    let meta = &t.relics[id];
    let level = integer(row, "level", 255)?;
    if level > meta.max_level {
        return Err(Invalid::Budget);
    }
    let pool = &t
        .relic_sub_affixes
        .get(&meta.sub_affix_id)
        .ok_or(Invalid::Definition)?
        .affixes;
    let mut subs = vec![];
    for sub in list(
        row,
        if future {
            "preview_substats"
        } else {
            "substats"
        },
    )? {
        let stat =
            Stat::scan(sub["key"].as_str().ok_or(Invalid::Affix)?, true).ok_or(Invalid::Affix)?;
        let mut x = sub["value"].as_f64().ok_or(Invalid::Affix)?;
        if !stat.flat() {
            x /= 100.;
        }
        let (sid, r) = pool
            .iter()
            .find(|(_, r)| r.property == stat)
            .ok_or(Invalid::Affix)?;
        if exact && (!sub["count"].is_null() || !sub["step"].is_null()) {
            let entry = json!({"id":sid,"count":sub["count"],"step":sub["step"]});
            let actual = sub_value(r, &entry, if future { 0 } else { level / 3 }, true)?.1;
            if (actual - x).abs() > 1e-7_f64.max(1e-5 * actual.abs().max(x.abs())) {
                return Err(Invalid::Affix);
            }
            if !future {
                subs.push(entry);
                continue;
            }
            x = actual;
        }
        subs.push(json!({"id":sid,"display":x}));
    }
    Ok(json!({"id":id,"main":k,"level":level,"subs":subs}))
}
fn present(x: &Value) -> bool {
    match x {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}
fn text(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}
fn rows<'a>(v: &'a Value, k: &str) -> std::result::Result<&'a [Value], String> {
    list(v, k).map_err(|_| "数据应为数组".into())
}

pub fn import(db: &dyn BuildSource, doc: &Value) -> std::result::Result<Value, String> {
    let obj = doc.as_object().ok_or("需要 JSON 对象")?;
    let raw = obj.contains_key("detailInfo");
    let only = !obj.is_empty()
        && obj
            .keys()
            .all(|k| matches!(k.as_str(), "relics" | "light_cones"));
    let arch = !raw && doc["source"] == "reliquary_archiver" && doc["version"] == 4;
    let source = if raw {
        "MiHoMo"
    } else if only {
        "纯装备清单"
    } else if arch {
        "Reliquary Archiver v4"
    } else if doc["source"] == "HSR-Scanner" && doc["version"] == 4 {
        "HSR-Scanner v4"
    } else {
        return Err(
            "需要 Reliquary Archiver v4、HSR-Scanner v4、纯装备清单或 MiHoMo 原始 detailInfo JSON"
                .into(),
        );
    };
    let mut people = vec![];
    let mut cones = vec![];
    let mut relics = vec![];
    if raw {
        let info = &doc["detailInfo"];
        if !info.is_object() {
            return Err("缺少展示角色数据".into());
        }
        people.extend(rows(info, "avatarDetailList")?);
        people.extend(rows(info, "assistAvatarList")?);
    } else {
        people.extend(rows(doc, "characters")?);
        cones.extend(rows(doc, "light_cones")?.iter().map(|r| (String::new(), r)));
        relics.extend(rows(doc, "relics")?.iter().map(|r| (String::new(), r)));
    }
    let mut out = json!({"source":source,"characters":{},"records":{},"cones":[],"relics":[]});
    let mut issues = vec![];
    for (idx, row) in people.into_iter().enumerate() {
        let i = idx + 1;
        if !row.is_object() {
            issues.push(format!("角色 #{i} 跳过：格式异常"));
            continue;
        }
        let owner = row
            .get(if raw { "avatarId" } else { "id" })
            .map(text)
            .unwrap_or_default();
        if out["characters"].get(&owner).is_some() {
            issues.push(format!("角色 #{i} 重复，保留第一份"));
            continue;
        }
        if raw {
            match list(row, "relicList") {
                Ok(v) => relics.extend(v.iter().map(|r| (owner.clone(), r))),
                Err(_) => issues.push(format!("角色 #{i} 遗器列表格式异常")),
            }
            if present(&row["equipment"]) {
                cones.push((owner.clone(), &row["equipment"]));
            }
        }
        let Ok(b) = baseline(db, &owner) else {
            issues.push(format!("角色 #{i} 跳过：未知 ID"));
            continue;
        };
        out["characters"][&owner] = b;
        match record(db, &owner, row, raw) {
            Ok(v) => out["records"][&owner] = v,
            Err(_) => issues.push(format!("角色 #{i} 原练度异常，仍按统一满练度试装")),
        }
    }
    let t = db.tables();
    let map = templates(t);
    let mut slots: Vec<(String, String, Vec<usize>)> = vec![];
    for (group, label, items) in [("cones", "光锥", cones), ("relics", "遗器", relics)] {
        let mut seen = BTreeSet::new();
        for (idx, (mut owner, row)) in items.into_iter().enumerate() {
            let i = idx + 1;
            if arch && !row["_uid"].is_null() {
                let uid = text(&row["_uid"]);
                if uid.is_empty() || !seen.insert(uid) {
                    issues.push(format!("{label} #{i} 编号为空或重复，已跳过"));
                    continue;
                }
            }
            if !raw && present(&row["location"]) {
                owner = text(&row["location"]);
            }
            let parsed = if group == "cones" {
                cone(t, row, raw).map(|v| (v, "cone".to_owned()))
            } else {
                let item = if raw {
                    raw_relic(row)
                } else {
                    scan(t, &map, row, arch, false)
                };
                item.and_then(|mut v| {
                    let stats = affixes(t, std::slice::from_ref(&v), true)?;
                    if !raw && present(&row["preview_substats"]) {
                        let checked = scan(t, &map, row, arch, true).and_then(|mut p| {
                            v["preview"] = p["subs"].take();
                            preview(t, &v, &stats.mods)
                        });
                        if checked.is_err() {
                            v.as_object_mut().unwrap().remove("preview");
                            issues.push(format!("遗器 #{i} 强化预览异常，已忽略预览"));
                        }
                    }
                    let slot = json!(t.relics[&key(&v["id"])?].slot);
                    Ok((v, slot.as_str().unwrap().to_owned()))
                })
            };
            let Ok((item, slot)) = parsed else {
                issues.push(format!("{label} #{i} 跳过：检查 ID、等级或词条"));
                continue;
            };
            if !owner.is_empty() && db.definition(&owner).is_none() {
                owner.clear();
                issues.push(format!("{label} #{i} 归属未知，已放入库存"));
            }
            let mut entry = json!({"item":item,"owner":owner,"slot":slot});
            if group == "cones" && !raw {
                if owner.is_empty() && row["equipped"] == true {
                    entry["unidentified_owner"] = json!(true);
                }
                if row["lock"].is_boolean() {
                    entry["locked"] = row["lock"].clone();
                }
            }
            let entries = out[group].as_array_mut().unwrap();
            let index = entries.len();
            entries.push(entry);
            if !owner.is_empty() {
                if let Some((_, _, ids)) =
                    slots.iter_mut().find(|(o, s, _)| *o == owner && *s == slot)
                {
                    ids.push(index);
                } else {
                    slots.push((owner, slot, vec![index]));
                }
            }
        }
    }
    for (owner, slot, ids) in slots {
        if out["characters"].get(&owner).is_none() {
            out["characters"][&owner] = baseline(db, &owner).map_err(|_| "未知角色行迹")?;
        }
        let group = if slot == "cone" { "cones" } else { "relics" };
        if ids.len() > 1 {
            issues.push(format!(
                "{owner} / {slot} 有 {} 件冲突，未自动穿戴",
                ids.len()
            ));
            for idx in ids {
                out[group][idx]["conflict"] = json!(true);
            }
            continue;
        }
        let item = out[group][ids[0]]["item"].clone();
        let b = &mut out["characters"][&owner];
        if slot == "cone" {
            b["cone"] = item;
        } else {
            b["relics"].as_array_mut().unwrap().push(item);
        }
    }
    if !["characters", "cones", "relics"]
        .iter()
        .any(|&k| present(&out[k]))
    {
        return Err("没有可识别的数据，请检查版本、角色 ID 和装备字段".into());
    }
    if only && obj.len() == 1 && obj.contains_key("light_cones") && !present(&out["characters"]) {
        if !issues.is_empty() {
            return Err("光锥清单含无效条目，未替换库存。".into());
        }
        out["cones_only"] = json!(true);
        out["source"] = json!("光锥清单");
    }
    out["issue_count"] = json!(issues.len());
    issues.truncate(50);
    out["issues"] = json!(issues);
    Ok(out)
}
