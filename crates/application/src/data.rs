//! Candidate admission and local export preview. Neither use case publishes state.
use crate::{
    classic,
    equipment::{
        build::{compile, viewer_panel},
        inventory::import,
        scoring::Scorer,
    },
};
use serde_json::{json, Value};
use star_domain::equipment::{BuildSource, Slot};
type Result<T> = std::result::Result<T, String>;
fn doc(bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}
pub fn validate(
    db: &dyn BuildSource,
    directory: Value,
    release: bool,
    digest: fn(&Value) -> String,
) -> Result<()> {
    let directory = classic::directory(directory)?;
    let chars = directory["characters"].as_object().ok_or("缺少角色目录")?;
    let t = db.tables();
    for (id, c) in chars {
        compile(db, &c["baseline"]).map_err(|_| "角色面板回算失败")?;
        let scorer = Scorer::new(db, id, &Value::Null)?;
        if release
            && (db.profile(id).is_none()
                || !scorer.profile.weights.keys().eq(scorer.weights.keys())
                || scorer
                    .profile
                    .weights
                    .values()
                    .any(|n| !(0.0..=2.).contains(n)))
        {
            return Err("评分权重缺失或超限".into());
        }
        for (i, slot) in Slot::ALL.iter().enumerate() {
            let Some(preferred) = scorer.profile.mains.get(slot) else {
                continue;
            };
            let group = t
                .relic_main_affixes
                .get(&(51 + i).to_string())
                .ok_or("缺少主词条表")?;
            if preferred
                .iter()
                .any(|k| !group.affixes.values().any(|r| r.property == *k))
            {
                return Err("未知的偏好主词条".into());
            }
        }
    }
    for (id, cone) in &t.light_cones {
        let owner = chars
            .keys()
            .find(|k| db.definition(k).is_some_and(|c| c.path == cone.path))
            .ok_or("未知光锥命途")?;
        for rank in 1..=5 {
            viewer_panel(db, &json!({"id":owner,"cone":{"id":id,"rank":rank}}))
                .map_err(|_| "光锥回算失败")?;
        }
    }
    let scorer = Scorer::new(db, "1002", &Value::Null)?;
    for (id, r) in &t.relics {
        let group = t
            .relic_main_affixes
            .get(&r.main_affix_id)
            .ok_or("缺少主词条组")?;
        for k in group.affixes.keys() {
            scorer
                .piece(&json!({"id":id,"main":k,"level":r.max_level}), true)
                .map_err(|_| "遗器回算失败")?;
        }
    }
    for (scene, obs) in [
        (
            include_bytes!("../../../examples/duo.json").as_slice(),
            include_bytes!("../../../examples/duo.synthetic.json").as_slice(),
        ),
        (
            include_bytes!("../../../examples/multihit.json").as_slice(),
            include_bytes!("../../../examples/multihit.synthetic.json").as_slice(),
        ),
    ] {
        if classic::calibrate(db, &doc(scene)?, &doc(obs)?, digest)?["failed"] != 0 {
            return Err("单靶校准不一致，未发布".into());
        }
    }
    let stock = import(
        db,
        &doc(include_bytes!("../../../examples/equipment.synthetic.json"))?,
    )?;
    if stock["issue_count"] != 0 || stock["relics"].as_array().is_none_or(|a| a.len() != 7) {
        return Err("库存回归验证失败".into());
    }
    Ok(())
}
pub fn preview(
    db: &dyn BuildSource,
    version: &str,
    date: &str,
    cones: bool,
    mut input: Value,
) -> Result<Value> {
    let n = |x: &Value| x.as_array().map_or(0, Vec::len);
    let mut stock = if cones {
        if input.as_object().is_none_or(|o| o.len() != 1) || n(&input["light_cones"]) == 0 {
            return Err("需要独立光锥清单。".into());
        }
        let mut stock = import(db, &input)?;
        if stock["issue_count"] != 0
            || stock["characters"]
                .as_object()
                .is_none_or(|m| !m.is_empty())
            || n(&stock["cones"]) != n(&input["light_cones"])
        {
            return Err("光锥清单含无效条目或角色归属，未替换库存。".into());
        }
        stock["source"] = format!("光锥清单 · {date}").into();
        stock
    } else {
        if !matches!(
            input["source"].as_str(),
            Some("reliquary_archiver" | "HSR-Scanner")
        ) || input["version"] != 4
            || n(&input["relics"]) + n(&input["light_cones"]) == 0
        {
            return Err("需要含装备的 Reliquary 或 HSR-Scanner v4 导出。".into());
        }
        input.as_object_mut().unwrap().retain(|k, _| {
            matches!(
                k.as_str(),
                "source" | "version" | "characters" | "light_cones" | "relics"
            )
        });
        let mut stock = import(db, &input)?;
        if n(&stock["relics"]) + n(&stock["cones"]) == 0 {
            return Err("没有可识别的装备，未替换原库存。".into());
        }
        stock["source"] = format!(
            "{} · 导出 {date}",
            stock["source"].as_str().unwrap_or_default()
        )
        .into();
        stock
    };
    Ok(json!({"version":version,"stock":stock.take()}))
}
