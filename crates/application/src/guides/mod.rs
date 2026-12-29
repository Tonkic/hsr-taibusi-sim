//! Optional local guide. No recommendation is a combat formula or an inventory mutation.
mod team;
use crate::{
    content::battle,
    equipment::{
        build::{affixes, compile, key},
        inventory::{baseline, normalize_cone},
        optimize,
        scoring::{score_items, Scorer},
        Panel,
    },
    lab::{coverage, Lab},
};
use serde_json::{json, Value};
use star_domain::equipment::{BuildSource, Slot, Stat};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;
const BAD: &str = "攻略条目或选择无效";
fn list(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(|| BAD.into())
}
fn index(v: &Value) -> Result<usize> {
    v.as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or_else(|| BAD.into())
}
fn fields(q: &Value, allowed: &[&str]) -> Result<()> {
    if !q
        .as_object()
        .is_some_and(|o| o.keys().all(|k| allowed.contains(&k.as_str())))
    {
        return Err("未知攻略参数".into());
    }
    Ok(())
}
fn rank(q: &Value) -> Result<u8> {
    q.get("eidolon")
        .map_or(Some(0), Value::as_u64)
        .filter(|&n| n <= 6)
        .map(|n| n as u8)
        .ok_or_else(|| "星魂应为 0–6 的整数".into())
}
fn check(stop: &dyn Fn() -> bool) -> Result<()> {
    if stop() {
        Err("攻略计算已取消或超时".into())
    } else {
        Ok(())
    }
}
pub fn annotate(lab: Option<&Lab>, data: &mut Value, rank: u8) {
    if let Some(chars) = data["characters"].as_object_mut() {
        for (id, c) in chars {
            let mut status = coverage(lab, id, rank);
            let mut missing = vec![];
            let mut unresolved = vec![];
            if let Some(skills) = c["resolved"].as_object() {
                for (key, s) in skills {
                    if s["level"].is_null() {
                        unresolved.push(key.clone())
                    } else if s["params"].is_null() {
                        missing.push(key.clone())
                    }
                }
            }
            status["noParams"] = json!(missing);
            status["unresolvedLevel"] = json!(unresolved);
            c["coverage"] = status;
        }
    }
}
// Only expand the finite set alternatives in this verified branch. Main stat choices
// remain a predicate in the six-slot search, not a Cartesian product of searches.
fn combinations(gear: &Value) -> Result<Vec<Value>> {
    let outer = list(&gear["outer"])?;
    let mut result = vec![json!({"sets":{},"tiers":[]})];
    for (group, n) in outer
        .iter()
        .map(|v| (v, if outer.len() == 2 { 2 } else { 4 }))
        .chain(std::iter::once((&gear["inner"], 2)))
    {
        if list(group)?.is_empty() {
            continue;
        }
        let mut next = vec![];
        for entry in &result {
            for (tier, ids) in list(group)?.iter().enumerate() {
                for id in list(ids)? {
                    let sid = id.as_str().ok_or(BAD)?;
                    if !entry["sets"][sid].is_null() {
                        continue;
                    }
                    let mut row = entry.clone();
                    row["sets"][sid] = json!(n);
                    row["tiers"].as_array_mut().ok_or(BAD)?.push(json!(tier));
                    next.push(row);
                }
            }
        }
        result = next;
    }
    Ok(result)
}
fn scorer<'a>(db: &'a dyn BuildSource, id: &str, b: &Value) -> Result<Scorer<'a>> {
    let mut s = Scorer::new(db, id, &Value::Null)?;
    s.profile.mains.clear();
    let mains: BTreeMap<Slot, Vec<Vec<Value>>> =
        serde_json::from_value(b["mains"].clone()).map_err(|_| BAD)?;
    for (slot, tiers) in mains {
        for (tier, group) in tiers.into_iter().enumerate() {
            for choice in group {
                if choice == "*" {
                    let group = format!("5{}", slot as usize + 1);
                    for row in db
                        .tables()
                        .relic_main_affixes
                        .get(&group)
                        .ok_or(BAD)?
                        .affixes
                        .values()
                    {
                        s.priorities.entry((slot, row.property)).or_insert(tier);
                    }
                    continue;
                }
                let stat = serde_json::from_value(choice).map_err(|_| BAD)?;
                s.profile.mains.entry(slot).or_default().push(stat);
                s.priorities.entry((slot, stat)).or_insert(tier);
            }
        }
    }
    let subs = list(&b["substats"])?;
    if !subs.is_empty() {
        s.weights.values_mut().for_each(|w| *w = 0.);
        let mut other = 0.;
        let mut seen = std::collections::BTreeSet::new();
        for (i, tier) in subs.iter().enumerate() {
            let entries = list(tier)?;
            let max = entries
                .iter()
                .filter_map(|x| x["gain"].as_f64())
                .fold(0., f64::max);
            let base = 1. / (1. + i as f64);
            for e in entries {
                if e["stat"] == "*" {
                    other = base;
                    continue;
                }
                let k: Stat = serde_json::from_value(e["stat"].clone()).map_err(|_| BAD)?;
                if seen.insert(k) {
                    *s.weights.get_mut(&k).ok_or(BAD)? = base
                        * e["gain"]
                            .as_f64()
                            .filter(|_| max > 0.)
                            .map_or(1., |x| x / max);
                }
            }
        }
        for (k, w) in &mut s.weights {
            if !seen.contains(k) {
                *w = other;
            }
        }
        s.profile.source = "攻略 · 主副词条按优先级倒数，同级有收益时按组内最大值归一化".into();
    } else {
        s.profile.source = format!("攻略仅主词条 · 副词条沿用{}", s.profile.source);
    }
    for card in list(&b["cones"])? {
        s.cards.push((
            card["id"].as_str().ok_or(BAD)?.to_owned(),
            card["rank"].as_u64(),
        ));
    }
    Ok(s)
}
fn member_build<'a>(book: &'a Value, m: &'a Value) -> Result<&'a Value> {
    if let Some(b) = m.get("override") {
        return Ok(b);
    }
    book["profiles"][index(&m["profile"])?]["builds"]
        .get(index(&m["build"])?)
        .ok_or_else(|| BAD.into())
}
fn preview(lab: Option<&Lab>, id: &str, b: &Value, s: &Scorer<'_>, q: &Value) -> Result<Value> {
    if q.get("branch").is_none() && list(&b["gear"])?.len() != 1 {
        return Err("请明确选择套装分支".into());
    }
    let i = q.get("branch").map(index).transpose()?.unwrap_or(0);
    let gear = b["gear"].get(i).ok_or(BAD)?;
    let combos = combinations(gear)?;
    let mut sets = json!({});
    for combo in &combos {
        for (sid, n) in combo["sets"].as_object().ok_or(BAD)? {
            let k = sid.parse().map_err(|_| BAD)?;
            sets[sid] = json!(if !battle::known_set(k)
                || (n == 2 && k < 300 && !matches!(k, 106 | 115 | 117))
            {
                "静态"
            } else if matches!(k, 117 | 130) {
                "部分条件"
            } else {
                "含条件"
            });
        }
    }
    let mut cards = json!({});
    for (cid, _) in &s.cards {
        cards[cid] = json!(battle::card_coverage(cid.parse().map_err(|_| BAD)?));
    }
    let e = rank(q)?;
    Ok(
        json!({"id":id,"eidolon":e,"build":b,"branch":i,"combinations":combos,"weights":s.weights,"source":s.profile.source,"coverage":coverage(lab,id,e),"model2Cones":cards,"model2Sets":sets,"conditionsChecked":false}),
    )
}
fn targets(b: &Value, p: &Panel) -> Result<Vec<Value>> {
    let mut rows = vec![];
    for target in list(&b["panel"])? {
        let value = match target["stat"].as_str().ok_or(BAD)? {
            "暴击率" => 100. * p.crit_rate,
            "暴击伤害" => 100. * p.crit_dmg,
            "攻击力" => p.atk,
            "防御力" => p.def,
            "速度" => p.spd,
            "效果命中" => 100. * p.mods.get(Stat::StatusProbabilityBase),
            "击破特攻" => 100. * p.mods.get(Stat::BreakDamageAddedRatioBase),
            _ => return Err(BAD.into()),
        };
        let gap = if target["condition"] == "" {
            Some(target["value"].as_f64().ok_or(BAD)? - value)
        } else {
            None
        };
        rows.push(json!({"target":target,"staticValue":value,"gap":gap}));
    }
    Ok(rows)
}
fn retain(db: &dyn BuildSource, book: &Value, items: &Value) -> Result<Value> {
    let items = list(items)?;
    if items.len() > 5000 {
        return Err("库存超出上限".into());
    }
    let t = db.tables();
    let mut rows = vec![];
    for (i, v) in items.iter().enumerate() {
        affixes(t, std::slice::from_ref(v), true).map_err(|_| "遗器词条无效")?;
        let meta = &t.relics[&key(&v["id"]).map_err(|_| BAD)?];
        let main = t.relic_main_affixes[&meta.main_affix_id].affixes
            [&key(&v["main"]).map_err(|_| BAD)?]
            .property;
        let rule = &book["relics"][&meta.set_id];
        let slot = json!(meta.slot);
        let choices = rule["mains"][slot.as_str().ok_or(BAD)?].as_array();
        let main_match = choices
            .filter(|v| !v.is_empty())
            .map(|v| v.contains(&json!(main)) || v.iter().any(|x| x == "*"));
        rows.push(json!({"index":i,"set":meta.set_id,"slot":slot,"main":main,"covered":!rule.is_null(),"mainMatch":main_match,"profiles":rule["profiles"]}));
    }
    Ok(json!({"pieces":rows,"advisoryOnly":true}))
}
fn single<'a>(book: &'a Value, q: &Value, id: &str) -> Result<&'a Value> {
    let (pos, p) = list(&book["profiles"])?
        .iter()
        .enumerate()
        .find(|(_, p)| {
            p["ids"]
                .as_array()
                .is_some_and(|v| v.iter().any(|x| x == id))
        })
        .ok_or("攻略无此角色")?;
    match (q.get("build"), q.get("team")) {
        (Some(n), None) => p["builds"]
            .get(index(n)?)
            .ok_or_else(|| "攻略没有该养成方案".into()),
        (None, Some(n)) => {
            let m = list(&book["teams"][index(n)?]["members"])?
                .iter()
                .find(|m| m["profile"] == pos)
                .ok_or("角色不属于所选队伍")?;
            member_build(book, m)
        }
        _ => Err("请选择角色方案或队伍专用方案，不能同时指定".into()),
    }
}
fn optimize_one(
    db: &dyn BuildSource,
    s: Scorer<'_>,
    b: &Value,
    q: &Value,
    out: &mut Value,
    stop: &dyn Fn() -> bool,
) -> Result<()> {
    let mut input = q["input"].clone();
    fields(
        &input,
        &[
            "build",
            "items",
            "cones",
            "mains",
            "borrow",
            "unknown",
            "width",
            "top",
            "speed",
            "crit",
            "objective",
            "runs",
            "scenario",
        ],
    )?;
    if input["build"]["id"] != q["id"] {
        return Err("配装角色不一致".into());
    }
    let id = q["id"].as_str().ok_or(BAD)?;
    let choice = index(&q["combination"])?;
    input["sets"] = out["combinations"].get(choice).ok_or(BAD)?["sets"].clone();
    let access = team::Access::new(&input)?;
    for k in ["items", "cones"] {
        if let Some(entries) = input.get_mut(k) {
            let entries = entries
                .as_array_mut()
                .filter(|a| a.len() <= 5000)
                .ok_or(BAD)?;
            for entry in entries {
                if !access.allowed(entry, id)? {
                    *entry = json!({"conflict":true});
                } else {
                    entry["owner"] = json!(id);
                    entry["unidentified_owner"] = json!(false);
                }
            }
        }
    }
    input["borrow"] = json!(false);
    if input.get("cones").is_none() && !input["build"]["cone"].is_null() {
        let c = normalize_cone(db.tables(), &input["build"]["cone"]).map_err(|_| BAD)?;
        if !s.recommended(&c)
            || db.tables().light_cones[c["id"].as_str().ok_or(BAD)?].path
                != db.definition(id).ok_or(BAD)?.path
        {
            return Err("固定光锥命途、推荐或叠影不匹配".into());
        }
    }
    let mut result = optimize::guided(db, &input, stop, s)?;
    for row in result["results"].as_array_mut().ok_or(BAD)? {
        let mut spec = baseline(db, id).map_err(|_| BAD)?;
        spec["cone"] = match row["cone_index"].as_u64() {
            Some(i) => input["cones"][i as usize]["item"].clone(),
            None => input["build"]["cone"].clone(),
        };
        spec["relics"] = Value::Array(
            list(&row["indexes"])?
                .iter()
                .map(|i| Ok(input["items"][index(i)?]["item"].clone()))
                .collect::<Result<_>>()?,
        );
        row["targets"] = json!(targets(b, &compile(db, &spec).map_err(|_| BAD)?.stats)?);
    }
    out["combination"] = json!(choice);
    out["optimization"] = result;
    Ok(())
}
/// `book` is supplied by the verified offline loader, never by an HTTP body.
pub fn apply(
    db: &dyn BuildSource,
    lab: Option<&Lab>,
    book: &Value,
    q: &Value,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    check(stop)?;
    if book["release"] != db.snapshot()
        || q.get("release").is_some_and(|v| v != &book["release"])
        || q.get("digest").is_some_and(|v| v != &book["digest"])
    {
        return Err("攻略或数据版本已变化".into());
    }
    let action = q["action"].as_str().ok_or(BAD)?;
    let mut keys = vec!["action", "release", "digest"];
    match action {
        "retain" => keys.push("items"),
        "team" | "allocate" => {
            keys.extend(["team", "protagonist", "choices"]);
            if action == "allocate" {
                keys.push("input");
            }
        }
        "preview" | "score" | "optimize" => {
            keys.extend(["id", "build", "team", "branch", "eidolon"]);
            if action == "score" {
                keys.push("items");
            } else if action == "optimize" {
                keys.extend(["combination", "input"]);
            }
        }
        _ => return Err("未知攻略操作".into()),
    }
    fields(q, &keys)?;
    let mut out = match action {
        "retain" => retain(db, book, &q["items"])?,
        "team" | "allocate" => team::run(db, lab, book, q, stop)?,
        _ => {
            let id = q["id"].as_str().ok_or(BAD)?;
            let b = single(book, q, id)?;
            let s = scorer(db, id, b)?;
            let mut out = preview(lab, id, b, &s, q)?;
            if action == "score" {
                list(&q["items"])?;
                out["scoring"] = score_items(&s, q)?;
            }
            if action == "optimize" {
                optimize_one(db, s, b, q, &mut out, stop)?;
            }
            out
        }
    };
    out["action"] = json!(action);
    out["release"] = book["release"].clone();
    out["digest"] = book["digest"].clone();
    Ok(out)
}
