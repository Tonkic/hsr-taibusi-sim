//! Four-person static allocation, independent of admission to a battle model.
use super::*;
use crate::lab::allocation::matching::{assign, Row};
pub(super) struct Access {
    borrow: bool,
    unknown: bool,
}
impl Access {
    pub(super) fn new(q: &Value) -> Result<Self> {
        let flag = |k: &str| {
            q.get(k)
                .map_or(Some(false), Value::as_bool)
                .ok_or("借用授权必须为布尔值")
        };
        Ok(Self {
            borrow: flag("borrow")?,
            unknown: flag("unknown")?,
        })
    }
    pub(super) fn allowed(&self, e: &Value, id: &str) -> Result<bool> {
        if !e.is_object()
            || ["conflict", "unidentified_owner", "locked"]
                .iter()
                .any(|k| e.get(k).is_some_and(|v| !v.is_boolean()))
            || !(e["owner"].is_null() || e["owner"].is_string())
        {
            return Err("库存归属格式错误".into());
        }
        Ok(e["conflict"] != true
            && (self.unknown || e["unidentified_owner"] != true)
            && (self.borrow || e["owner"].is_null() || e["owner"] == "" || e["owner"] == id))
    }
}
struct Member<'a> {
    id: &'a str,
    b: &'a Value,
    score: Scorer<'a>,
    view: Value,
}
fn layouts(sets: &Value) -> Result<Vec<[u16; 6]>> {
    let mut outer = vec![];
    let mut inner = 0;
    for (sid, n) in sets.as_object().ok_or(BAD)? {
        let s = sid.parse::<u16>().map_err(|_| BAD)?;
        if s >= 300 {
            inner = s;
        } else {
            outer.extend(std::iter::repeat_n(s, index(n)?));
        }
    }
    outer.resize(4, 0);
    let mut out = vec![];
    for i in 0..3 {
        for j in i + 1..4 {
            let mut row = [outer[3]; 6];
            row[i] = outer[0];
            row[j] = outer[0];
            row[4] = inner;
            row[5] = inner;
            if !out.contains(&row) {
                out.push(row);
            }
        }
    }
    Ok(out)
}
fn relics(
    members: &[Member<'_>],
    items: &[Value],
    access: &Access,
    stop: &dyn Fn() -> bool,
) -> Result<Vec<Vec<usize>>> {
    let mut tables = vec![];
    let mut patterns = vec![];
    for m in members {
        let combo = &m.view["combinations"][index(&m.view["combination"])?];
        let plans = layouts(&combo["sets"])?;
        let mut rows = BTreeMap::<(usize, u16), Row>::new();
        for (j, e) in items.iter().enumerate() {
            if j % 64 == 0 {
                check(stop)?;
            }
            if !access.allowed(e, m.id)? {
                continue;
            }
            let piece = m.score.piece(&e["item"], false).map_err(|_| "遗器无效")?;
            let (slot, main): (Slot, Stat) =
                serde_json::from_value(json!([piece["slot"], piece["main"]])).map_err(|_| BAD)?;
            if !m.score.allows(slot, main) {
                continue;
            }
            let sid = piece["set"]
                .as_str()
                .ok_or(BAD)?
                .parse::<u16>()
                .map_err(|_| BAD)?;
            let k = slot as usize;
            let required = if plans[0][k] == 0 { 0 } else { sid };
            rows.entry((k, required))
                .or_default()
                .insert(j, piece["score"].as_f64().ok_or(BAD)?);
        }
        // Exactly four members: no assignment ever needs a fifth-best edge.
        for row in rows.values_mut() {
            let mut v: Vec<_> = row.iter().map(|(&k, &x)| (k, x)).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            *row = v.into_iter().take(4).collect();
        }
        tables.push(rows);
        patterns.push(plans);
    }
    let mut best = None;
    let mut score = f64::NEG_INFINITY;
    // At most 6^4 layouts, even when every member uses two different 2-piece sets.
    'layout: for mut code in 0..patterns.iter().map(Vec::len).product::<usize>() {
        check(stop)?;
        let selected: Vec<_> = patterns
            .iter()
            .map(|p| {
                let i = code % p.len();
                code /= p.len();
                p[i]
            })
            .collect();
        let mut picks = vec![vec![]; 4];
        let mut total = 0.;
        for slot in 0..6 {
            let Some(rows) = tables
                .iter()
                .zip(&selected)
                .map(|(t, p)| t.get(&(slot, p[slot])))
                .collect::<Option<Vec<_>>>()
            else {
                continue 'layout;
            };
            let Some(ids) = assign(&rows) else {
                continue 'layout;
            };
            for (i, j) in ids.into_iter().enumerate() {
                total += rows[i][&j];
                picks[i].push(j);
            }
        }
        if total > score {
            score = total;
            best = Some(picks);
        }
    }
    best.ok_or_else(|| "所选套装、主词条或归属下没有可独占的四人六槽配装".into())
}
fn allocate(
    db: &dyn BuildSource,
    members: &mut [Member<'_>],
    input: &Value,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    fields(
        input,
        &["items", "cones", "borrow", "unknown", "countBy", "cap"],
    )?;
    let access = Access::new(input)?;
    let items = list(&input["items"])?;
    let cones = list(&input["cones"])?;
    if items.len() > 5000 || cones.len() > 5000 {
        return Err("库存超出上限".into());
    }
    let copies = match input.get("countBy").map(Value::as_str) {
        None | Some(Some("item")) => false,
        Some(Some("copy")) => true,
        _ => return Err(BAD.into()),
    };
    let cap = input.get("cap").map(index).transpose()?.unwrap_or(48);
    if cap > 48 {
        return Err(BAD.into());
    }
    let mut cost = 0;
    let mut bare = vec![];
    for m in members.iter() {
        cost += usize::from(db.definition(m.id).ok_or(BAD)?.rarity == 5)
            * (1 + rank(&m.view)? as usize);
        bare.push(
            compile(db, &baseline(db, m.id).map_err(|_| BAD)?)
                .map_err(|_| BAD)?
                .stats,
        );
    }
    let mut dp = BTreeMap::from([((0usize, cost), (0., [0usize; 4]))]);
    for (j, e) in cones.iter().enumerate() {
        check(stop)?;
        let card = normalize_cone(db.tables(), &e["item"]).map_err(|_| "光锥无效")?;
        let meta = db
            .tables()
            .light_cones
            .get(card["id"].as_str().ok_or(BAD)?)
            .ok_or(BAD)?;
        let price = usize::from(meta.rarity == 5) * if copies { index(&card["rank"])? } else { 1 };
        let old = dp.clone();
        for (i, m) in members.iter().enumerate() {
            if !access.allowed(e, m.id)?
                || meta.path != db.definition(m.id).ok_or(BAD)?.path
                || !m.score.recommended(&card)
            {
                continue;
            }
            let mut spec = baseline(db, m.id).map_err(|_| BAD)?;
            spec["cone"] = card.clone();
            let gain = m
                .score
                .cone_value(&bare[i], &compile(db, &spec).map_err(|_| BAD)?.stats);
            for (&(mask, g), &(value, mut ids)) in &old {
                if mask & (1 << i) != 0 || g + price > cap {
                    continue;
                }
                ids[i] = j;
                let dest = (mask | (1 << i), g + price);
                if dp.get(&dest).is_none_or(|x| x.0 < value + gain) {
                    dp.insert(dest, (value + gain, ids));
                }
            }
        }
    }
    let (&(_, gold), &(_, cards)) = dp
        .iter()
        .filter(|((mask, _), _)| *mask == 15)
        .max_by(|a, b| a.1 .0.total_cmp(&b.1 .0).then(b.0.cmp(a.0)))
        .ok_or("金数、归属、推荐叠影或同命途光锥不足")?;
    let chosen = relics(members, items, &access, stop)?;
    let mut worn = json!({});
    for (i, m) in members.iter_mut().enumerate() {
        let mut spec = baseline(db, m.id).map_err(|_| BAD)?;
        spec["cone"] = normalize_cone(db.tables(), &cones[cards[i]]["item"]).map_err(|_| BAD)?;
        spec["relics"] = Value::Array(
            chosen[i]
                .iter()
                .map(|&j| {
                    let item = &items[j]["item"];
                    let mut v = json!({});
                    for k in ["id", "level", "main", "subs"] {
                        if let Some(x) = item.get(k) {
                            v[k] = x.clone();
                        }
                    }
                    v
                })
                .collect(),
        );
        let panel = compile(db, &spec).map_err(|_| BAD)?;
        m.view["equipment"] = json!({"indexes":chosen[i],"coneIndex":cards[i],"panel":panel.view,"targets":targets(m.b,&panel.stats)?});
        worn[m.id] = json!({"id":m.id,"eidolon":m.view["eidolon"],"cone":spec["cone"],"relics":spec["relics"]});
    }
    Ok(json!({"worn":worn,"gold":gold,"staticOnly":true}))
}
pub(super) fn run(
    db: &dyn BuildSource,
    lab: Option<&Lab>,
    book: &Value,
    q: &Value,
    stop: &dyn Fn() -> bool,
) -> Result<Value> {
    let t = book["teams"].get(index(&q["team"])?).ok_or(BAD)?;
    let mut members = vec![];
    let mut missing = vec![];
    let mut missing3 = vec![];
    let mut missing4 = vec![];
    let mut main = false;
    if let Some(opts) = q.get("choices") {
        if list(opts)?.len() != 4 {
            return Err(BAD.into());
        }
    }
    let allocation = q["action"] == "allocate";
    for (i, m) in list(&t["members"])?.iter().enumerate() {
        let ids = list(&book["profiles"][index(&m["profile"])?]["ids"])?;
        let id = if ids.len() == 1 {
            &ids[0]
        } else {
            main = true;
            ids.iter()
                .find(|x| **x == q["protagonist"])
                .ok_or("请明确选择当前命途的开拓者 ID")?
        }
        .as_str()
        .ok_or(BAD)?;
        let empty = json!({});
        let opt = q["choices"].get(i).unwrap_or(&empty);
        fields(
            opt,
            if allocation {
                &["branch", "combination", "eidolon"]
            } else {
                &["branch", "eidolon"]
            },
        )?;
        let b = member_build(book, m)?;
        let score = scorer(db, id, b)?;
        let mut view = preview(lab, id, b, &score, opt)?;
        if allocation {
            let j = index(&opt["combination"])?;
            view["combinations"].get(j).ok_or(BAD)?;
            view["combination"] = json!(j);
        }
        let models = list(&view["coverage"]["models"])?;
        if !models.contains(&json!(4)) {
            missing4.push(id);
        }
        if !models.contains(&json!(3)) {
            missing3.push(id);
        }
        if !models.contains(&json!(2)) {
            missing.push(id);
        }
        view["config"] = m["config"].clone();
        view["override"] = json!(m.get("override").is_some());
        members.push(Member { id, b, score, view });
    }
    if members.len() != 4 || (!main && q.get("protagonist").is_some()) {
        return Err(BAD.into());
    }
    let mut out = json!({"team":t,"tierScope":book["tierScope"],"missingModel2":missing});
    out["missingModel3"] = json!(missing3);
    out["missingModel4"] = json!(missing4);
    if allocation {
        out["allocation"] = allocate(db, &mut members, &q["input"], stop)?;
    }
    out["members"] = Value::Array(members.into_iter().map(|m| m.view).collect());
    Ok(out)
}
