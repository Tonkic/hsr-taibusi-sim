use serde_json::{json, Value};
use star_application::classic::*;
use star_infrastructure::catalog::Catalog;
use std::{env, fs, path::PathBuf};
fn root() -> PathBuf {
    env::var_os("STAR_TEST_DATA").unwrap().into()
}
fn example(name: &str) -> Value {
    serde_json::from_slice(
        &fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/{name}.json")),
        )
        .unwrap(),
    )
    .unwrap()
}
fn eq(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => assert_eq!(x.as_f64(), y.as_f64(), "{path}"),
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}");
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                eq(u, v, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert!(
                x.keys().eq(y.keys()),
                "{path}: {:?} vs {:?}",
                x.keys(),
                y.keys()
            );
            for (k, v) in x {
                eq(v, &y[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn schema_one_and_reactions() {
    let db = Catalog::active(&root()).unwrap();
    let mut q = example("multihit");
    let mut x = execute(&db, &q, true).unwrap();
    let events = x["replay"]["result"]["events"].as_array().unwrap();
    assert_eq!(
        events
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["cast", "damage", "damage", "break", "damage", "slow", "energy"]
    );
    assert_eq!(events[3]["hit"], 2);
    assert_eq!(x["frames"][1]["slow"], true);
    assert_eq!(x["frames"][1]["team"]["1002"]["energy"], 30.);
    let r = &mut x["replay"];
    r["scenario"]["enemy"]["weakness"] = json!("Wind");
    assert!(verify(&db, r).is_ok());
    assert!(execute(&db, &r["scenario"], false).is_err());
    r["result"]["events"][2]["crit"] = json!(1);
    assert!(verify(&db, r).unwrap_err().contains("event 2"));
    r["schema"] = json!(true);
    assert!(verify(&db, r).unwrap_err().contains("snapshot"));
    for (hp, n) in [(1, 3), (200, 4), (500, 5)] {
        q["enemy"]["hp"] = json!(hp);
        let x = execute(&db, &q, false).unwrap();
        assert_eq!(x["result"]["outcome"], "win");
        assert_eq!(x["result"]["events"].as_array().unwrap().len(), n);
    }
    for bad in [
        json!(null),
        json!({"skill":[]}),
        json!({"skill":[{"weight":true,"toughness":20}]}),
        json!({"skill":[{"weight":1,"toughness":10}]}),
        json!({"skill":[{"weight":1,"toughness":20.0}]}),
    ] {
        q["team"][0]["hits"] = bad;
        assert!(execute(&db, &q, true).unwrap_err().contains("hits"));
    }
    let mut q = example("duo");
    let scene = Scenario::parse(&db, &q).unwrap();
    assert_eq!(scene.batch(100).unwrap()["mean_damage"], 54051.34741735199);
    for seed in 7..107 {
        let full = scene.trial(seed, false);
        let summary = scene.trial(seed, true);
        for k in ["outcome", "av", "damage", "seed"] {
            assert_eq!(full[k], summary[k]);
        }
        let heals: Vec<_> = full["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| matches!(e["kind"].as_str(), Some("heal" | "regen")))
            .collect();
        assert_eq!(json!(heals), summary["events"]);
    }
    q["av"] = json!(3001);
    assert!(execute(&db, &q, true).is_err());
    q["av"] = json!(0);
    assert_eq!(
        execute(&db, &q, true).unwrap()["frames"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    q["seed"] = json!(9007199254740993u64);
    let mut r = execute(&db, &q, false).unwrap();
    r["result"]["seed"] = json!(9007199254740992.0);
    assert!(verify(&db, &r).is_err());
    assert!(execute(&db, &q, true).is_err());
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn calibration_boundaries() {
    let db = Catalog::active(&root()).unwrap();
    let q = example("duo");
    let mut obs = example("duo.synthetic");
    let check = |v: &Value| calibrate(&db, &q, v, Catalog::json_digest);
    assert_eq!(check(&obs).unwrap()["passed"], 6);
    obs["checks"][3]["occurrence"] = json!(1);
    assert_eq!(check(&obs).unwrap()["checks"][3]["status"], "crit_mismatch");
    obs["checks"][3]["occurrence"] = json!(3);
    assert_eq!(check(&obs).unwrap()["checks"][3]["available"], 2);
    obs["checks"][3]["crit"] = json!(1);
    assert!(check(&obs).unwrap_err().contains("checks[3]"));
    obs["checks"] =
        json!([{"kind":"panel","actor":"1105","field":"spd","observed":100,"tolerance":2}]);
    assert_eq!(check(&obs).unwrap()["passed"], 1);
    obs["checks"][0]["tolerance"] = json!(1.99);
    assert_eq!(check(&obs).unwrap()["failed"], 1);
    let mut obs = example("multihit.synthetic");
    obs["checks"][0].as_object_mut().unwrap().remove("hit");
    assert!(
        calibrate(&db, &example("multihit"), &obs, Catalog::json_digest)
            .unwrap_err()
            .contains("requires a hit")
    );
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn frozen_classic() {
    let db = Catalog::active(&root()).unwrap();
    let q = example("duo");
    let x = execute(&db, &q, true).unwrap();
    assert_eq!(x, execute(&db, &x["replay"], true).unwrap());
    assert_eq!(x["replay"]["result"]["damage"], 52632.3648432);
    let Some(file) = env::var_os("STAR_TEST_CLASSIC") else {
        return;
    };
    let data: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    for (i, row) in data["cases"].as_array().unwrap().iter().enumerate() {
        let r = &row["replay"];
        let q = &r["scenario"];
        let scene = Scenario::parse(&db, q).unwrap();
        let result = scene.trial(scene.seed, false);
        eq(&result, &r["result"], &format!("case {i}"));
        let summary = scene.trial(scene.seed, true);
        for k in ["seed", "av", "damage", "outcome"] {
            eq(&summary[k], &r["result"][k], k);
        }
        if scene.check_viewer(1).is_ok() {
            let x = execute(&db, r, true).unwrap();
            let frames = x["frames"].as_array().unwrap();
            let steps = row["steps"].as_array().unwrap();
            assert_eq!(frames.len(), steps.len());
            for (j, (frame, step)) in frames.iter().zip(steps).enumerate() {
                for (k, v) in step.as_object().unwrap() {
                    if k == "totals" {
                        for (id, d) in v.as_object().unwrap() {
                            eq(&frame["team"][id]["damage"], d, "total");
                        }
                    } else {
                        eq(&frame[k], v, &format!("case {i} frame {j} {k}"));
                    }
                }
            }
        }
    }
    for r in data["old"].as_array().unwrap() {
        let old = Catalog::for_replay(&root(), r["snapshot"].as_str().unwrap()).unwrap();
        verify(&old, r).unwrap();
    }
    for (i, name) in ["duo", "multihit"].iter().enumerate() {
        let report = calibrate(
            &db,
            &example(name),
            &example(&format!("{name}.synthetic")),
            Catalog::json_digest,
        )
        .unwrap();
        eq(&report, &data["reports"][i], name);
    }
    eq(
        &Scenario::parse(&db, &q).unwrap().batch(100).unwrap(),
        &data["batch"],
        "batch",
    );
}
