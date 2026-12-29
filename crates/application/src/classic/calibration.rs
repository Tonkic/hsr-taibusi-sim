use super::*;
use scenario::ACTIONS;
use std::collections::BTreeMap;
fn nonempty(x: &Value) -> bool {
    x.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn validate(scene: &Scenario, r: &Value) -> Result<()> {
    let mut keys = BTreeSet::from(["kind", "actor", "field", "observed", "tolerance"]);
    let kind = r["kind"].as_str().ok_or("Missing kind")?;
    let field = r["field"].as_str().ok_or("Missing field")?;
    if kind == "panel" {
        if !matches!(
            field,
            "hp" | "atk" | "def" | "spd" | "crit_rate" | "crit_dmg"
        ) {
            return Err("Invalid panel field".into());
        }
    } else {
        keys.insert("occurrence");
        if r["occurrence"].as_u64().unwrap_or(0) == 0 {
            return Err("occurrence must be a positive integer".into());
        }
        if field != "av" && (kind == "cast" || field != "amount") {
            return Err("Invalid event field".into());
        }
        match kind {
            "damage" | "cast" => {
                keys.insert("action");
                let idx = ACTIONS
                    .iter()
                    .position(|&s| r["action"] == s)
                    .ok_or("expected action basic, skill or ult")?;
                if kind == "damage" {
                    keys.insert("crit");
                    if !r["crit"].is_boolean() {
                        return Err("damage requires boolean crit".into());
                    }
                    if r.get("hit").is_some() {
                        keys.insert("hit");
                        if !(1..=32).contains(&r["hit"].as_u64().unwrap_or(0)) {
                            return Err("hit must be an integer from 1 to 32".into());
                        }
                    } else if scene
                        .team
                        .iter()
                        .any(|m| r["actor"] == m.id && m.hits[idx].len() > 1)
                    {
                        return Err("multi-hit damage requires a hit number".into());
                    }
                }
            }
            "heal" | "regen" | "incoming" => {
                keys.insert("target");
                if !nonempty(&r["target"]) {
                    return Err("Invalid target".into());
                }
            }
            "break" | "dot" => (),
            _ => return Err("Unsupported kind".into()),
        }
    }
    if !nonempty(&r["actor"]) || keys != r.as_object().unwrap().keys().map(String::as_str).collect()
    {
        return Err("Missing or unexpected keys or invalid actor".into());
    }
    for k in ["observed", "tolerance"] {
        if r[k].as_f64().is_none_or(|n| !(0.0..=1e15).contains(&n)) {
            return Err(format!("Invalid {k}"));
        }
    }
    Ok(())
}
type Key<'a> = (&'a str, &'a str, &'a str, &'a str, u64);
fn key(r: &Value) -> Key<'_> {
    let text = |k: &str| r[k].as_str().unwrap_or("");
    (
        text("kind"),
        text("actor"),
        text("action"),
        text("target"),
        if r["kind"] == "damage" {
            r["hit"].as_u64().unwrap_or(1)
        } else {
            0
        },
    )
}
pub fn calibrate(
    db: &dyn BuildSource,
    q: &Value,
    obs: &Value,
    digest: fn(&Value) -> String,
) -> Result<Value> {
    if obs.as_object().is_none_or(|m| m.len() != 3)
        || !matches!(obs["source"].as_str(), Some("synthetic" | "measured"))
        || !nonempty(&obs["reference"])
    {
        return Err("expected source, reference and checks".into());
    }
    let rows = obs["checks"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("expected a nonempty checks list")?;
    let scene = Scenario::parse(db, q)?;
    for (i, row) in rows.iter().enumerate() {
        validate(&scene, row).map_err(|s| format!("checks[{i}]: {s}"))?;
    }
    let result = scene.trial(scene.seed, false);
    let mut index = BTreeMap::<Key, Vec<_>>::new();
    for (i, e) in result["events"].as_array().unwrap().iter().enumerate() {
        index.entry(key(e)).or_default().push((i, e));
    }
    let mut checks = rows.clone();
    let mut passed = 0;
    for r in &mut checks {
        let field = r["field"].as_str().unwrap().to_owned();
        let actual = if r["kind"] == "panel" {
            let p = &result["team"][r["actor"].as_str().unwrap()]["panel"];
            if p.is_null() {
                r["status"] = json!("missing");
                continue;
            }
            &p[&field]
        } else {
            let matches = index.get(&key(r)).map_or(&[][..], Vec::as_slice);
            let Some(&(i, e)) = matches.get((r["occurrence"].as_u64().unwrap() - 1) as usize)
            else {
                let available = matches.len();
                r["status"] = json!("missing");
                r["available"] = json!(available);
                continue;
            };
            r["event_index"] = json!(i);
            r["av"] = e["av"].clone();
            if !e["hit"].is_null() {
                r["hit"] = e["hit"].clone();
                r["hit_count"] = e["hit_count"].clone();
            }
            if r.get("crit").is_some() && r["crit"] != e["crit"] {
                r["status"] = json!("crit_mismatch");
                r["actual_crit"] = e["crit"].clone();
                continue;
            }
            &e[&field]
        };
        let observed = r["observed"].as_f64().unwrap();
        let delta = actual.as_f64().unwrap() - observed;
        let error = delta.abs();
        r["actual"] = actual.clone();
        r["delta"] = json!(delta);
        r["absolute_error"] = json!(error);
        let rel = error / observed;
        r["relative_error"] = json!(rel.is_finite().then_some(rel));
        r["status"] = if error <= r["tolerance"].as_f64().unwrap() {
            passed += 1;
            json!("pass")
        } else {
            json!("out_of_tolerance")
        };
    }
    let mut warnings = json!({});
    for m in &scene.team {
        let w = &m.build.view["warnings"];
        if w.as_array().is_some_and(|a| !a.is_empty()) {
            warnings[&m.id] = w.clone();
        }
    }
    Ok(
        json!({"source":obs["source"],"reference":obs["reference"],"snapshot":db.snapshot(),"scenario_sha256":digest(q),"seed":scene.seed,"warnings":warnings,"passed":passed,"failed":rows.len()-passed,"checks":checks}),
    )
}
