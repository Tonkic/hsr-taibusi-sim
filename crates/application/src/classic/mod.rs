//! Schema-1 single-target rules. No dependency on the endgame random stream or clock.
mod battle;
mod calibration;
mod random;
mod scenario;
mod trace;
pub use calibration::calibrate;
pub use scenario::Scenario;
use serde_json::{json, Value};
use star_domain::equipment::BuildSource;
use std::collections::BTreeSet;
pub(crate) use trace::fsum;
type Result<T> = std::result::Result<T, String>;
pub fn objectives(id: &str) -> &'static [&'static str] {
    match id {
        "1002" => &["damage", "score"],
        "1105" => &["heal", "damage", "score"],
        _ => &["score"],
    }
}
pub fn directory(mut data: Value) -> Result<Value> {
    data["kits"] = json!(["1002", "1105"]);
    for (id, row) in data["characters"]
        .as_object_mut()
        .ok_or("Invalid character table")?
    {
        row["objectives"] = json!(objectives(id));
    }
    Ok(data)
}
const MISMATCH: &str = "Replay schema or data snapshot mismatch";

// Only compare integer vs float as equal when the integer survives the conversion.
fn int_float(i: &Value, f: &Value) -> bool {
    let x = f.as_f64().unwrap();
    let n = i
        .as_i64()
        .map(i128::from)
        .or_else(|| i.as_u64().map(i128::from));
    x.fract() == 0. && n == Some(x as i128)
}
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same(v, w))
        }
        (Value::Number(x), Value::Number(y)) if x.is_f64() != y.is_f64() => {
            if x.is_f64() {
                int_float(b, a)
            } else {
                int_float(a, b)
            }
        }
        _ => a == b,
    }
}
fn compare(actual: &Value, expected: &Value) -> Result<()> {
    let events = expected["events"]
        .as_array()
        .ok_or("Invalid replay result")?;
    let fresh = actual["events"].as_array().unwrap();
    for (i, (a, b)) in fresh.iter().zip(events).enumerate() {
        if !same(a, b) {
            return Err(format!("Replay diverged at event {i} (AV {})", a["av"]));
        }
    }
    if fresh.len() != events.len()
        || actual.as_object().unwrap().len() != expected.as_object().unwrap().len()
        || actual
            .as_object()
            .unwrap()
            .iter()
            .any(|(k, v)| k != "events" && expected.get(k).is_none_or(|w| !same(v, w)))
    {
        return Err("Replay length or final state mismatch".into());
    }
    Ok(())
}
pub fn execute(db: &dyn BuildSource, q: &Value, viewer: bool) -> Result<Value> {
    let replay = q.get("scenario").is_some();
    let mut config = q.get("scenario").unwrap_or(q).clone();
    if replay {
        if q["schema"].as_u64() != Some(1) || q["snapshot"] != db.snapshot() {
            return Err(MISMATCH.into());
        }
        if let Some(weak) = config["enemy"]["weakness"].as_str() {
            config["enemy"]["weakness"] = json!([weak]);
        }
    }
    let scene = Scenario::parse(db, &config)?;
    if viewer {
        scene.check_viewer(1)?;
    }
    let result = scene.trial(scene.seed, false);
    if viewer && result["events"].as_array().unwrap().len() > 10000 {
        return Err("Too many events for the viewer. Reduce AV or hit count.".into());
    }
    if replay {
        compare(&result, &q["result"])?;
    }
    let mut record = json!({"schema":1,"snapshot":db.snapshot()});
    record["scenario"] = config;
    record["result"] = result;
    if !viewer {
        return Ok(record);
    }
    let mut payload = json!({});
    payload["frames"] = trace::frames(&scene, &record["result"]);
    payload["replay"] = record;
    Ok(payload)
}
pub fn verify(db: &dyn BuildSource, q: &Value) -> Result<Value> {
    if q.get("scenario").is_none() {
        return Err("Expected replay".into());
    }
    let checked = execute(db, q, false)?;
    let r = &checked["result"];
    Ok(
        json!({"verified":true,"events":r["events"].as_array().unwrap().len(),"outcome":r["outcome"]}),
    )
}
impl Scenario {
    pub fn batch(&self, runs: u64) -> Result<Value> {
        if !(1..=10000).contains(&runs) || self.seed > i64::MAX as u64 - (runs - 1) {
            return Err("Invalid run count or final seed".into());
        }
        let mut wins = 0;
        let mut damage = Vec::with_capacity(runs as usize);
        for seed in self.seed..self.seed + runs {
            let trial = self.trial(seed, true);
            wins += usize::from(trial["outcome"] == "win");
            damage.push(trial["damage"].as_f64().unwrap());
        }
        let warnings: BTreeSet<_> = self
            .team
            .iter()
            .flat_map(|m| m.build.view["warnings"].as_array().unwrap())
            .filter_map(Value::as_str)
            .collect();
        Ok(
            json!({"seed":self.seed,"runs":runs,"wins":wins,"mean_damage":trace::fsum(damage.iter().copied())/runs as f64,"min_damage":damage.iter().copied().reduce(f64::min),"max_damage":damage.iter().copied().reduce(f64::max),"warnings":warnings}),
        )
    }
}
