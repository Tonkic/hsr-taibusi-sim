use serde_json::{json, Value};
use star_application::{
    classic,
    equipment::{
        build::{affixes, viewer_panel},
        inventory::import,
        scoring::scores,
    },
};
use star_infrastructure::catalog::Catalog;
use std::{env, path::PathBuf};
fn db() -> Catalog {
    Catalog::active(&PathBuf::from(env::var_os("STAR_TEST_DATA").unwrap())).unwrap()
}
fn sample() -> Value {
    serde_json::from_str(include_str!("../../../examples/inventory.synthetic.json")).unwrap()
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn imports_are_allowlisted_and_physical() {
    let db = db();
    let mut doc = sample();
    for group in ["characters", "relics", "light_cones"] {
        doc[group][0]["cookie"] = json!("DO_NOT_COPY");
        doc[group][0]["_uid"] = json!("DO_NOT_COPY");
    }
    doc["metadata"] = json!({"uid":"DO_NOT_COPY"});
    let stock = import(&db, &doc).unwrap();
    assert!(!stock.to_string().contains("DO_NOT_COPY"));
    assert_eq!(stock["issue_count"], 0);
    let hero = &stock["characters"]["1002"];
    assert_eq!(hero["relics"].as_array().unwrap().len(), 6);
    assert_eq!(hero["cone"]["rank"], 5);
    let panel = viewer_panel(&db, hero).unwrap();
    assert_eq!(panel["warnings"][0], "Displayed substats: approximate");
    let mut q: Value = serde_json::from_str(include_str!("../../../examples/duo.json")).unwrap();
    q["team"][0] = hero.clone();
    let x = classic::execute(&db, &q, false).unwrap();
    classic::verify(&db, &x).unwrap();
    let hat = &doc["relics"][0];
    let cone = &doc["light_cones"][0];
    let conflict = import(&db, &json!({"light_cones":[cone,cone],"relics":[hat,hat]})).unwrap();
    assert_eq!(conflict["issue_count"], 2);
    assert!(conflict["characters"]["1002"].get("cone").is_none());
    assert_eq!(conflict["characters"]["1002"]["relics"], json!([]));
    for k in ["cones", "relics"] {
        assert!(conflict[k]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["conflict"] == true));
    }
    let raw = json!({"detailInfo":{"avatarDetailList":[{"avatarId":1002,"level":99,"equipment":{"tid":20000,"level":40,"promotion":2,"rank":2}}]}});
    let partial = import(&db, &raw).unwrap();
    assert_eq!(partial["issue_count"], 1);
    assert_eq!(partial["characters"]["1002"]["cone"]["level"], 40);
    assert!(import(&db, &json!({"light_cones":[{"id":20000},{"id":"bad"}]})).is_err());
    assert!(import(
        &db,
        &json!({"source":"HSR-Scanner","version":5,"relics":[hat]})
    )
    .is_err());
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn forecast_never_equips_future_rolls() {
    let db = db();
    let mut hat = sample()["relics"][0].clone();
    hat["substats"] = json!([]);
    hat["level"] = json!(0);
    hat["preview_substats"] = json!([{"key":"DEF","value":21.168774,"count":1,"step":2}]);
    let mut doc = json!({"source":"reliquary_archiver","version":4,"relics":[hat]});
    let stock = import(&db, &doc).unwrap();
    assert_eq!(stock["issue_count"], 0);
    let future = &stock["relics"][0]["item"];
    let mut current = future.clone();
    current.as_object_mut().unwrap().remove("preview");
    let panel = |v: &Value| viewer_panel(&db, &json!({"id":1002,"relics":[v]})).unwrap();
    assert_eq!(panel(future), panel(&current));
    let q = json!({"id":1002,"items":[future,current],"weights":{"DefenceDelta":2}});
    let v = scores(&db, &q).unwrap();
    let rows = &v["pieces"];
    assert_eq!(rows[0]["score"], rows[1]["score"]);
    assert_ne!(rows[0]["next_gain"], rows[1]["next_gain"]);
    assert_eq!(rows[0]["preview_count"], 1);
    doc["relics"][0]["preview_substats"][0]["count"] = json!(2);
    let bad = import(&db, &doc).unwrap();
    assert_eq!(bad["issue_count"], 1);
    assert_eq!(bad["relics"][0]["item"], current);
    for w in [
        json!({"SpeedDelta":true}),
        json!({"SpeedDelta":2.01}),
        json!({"bad":0}),
    ] {
        assert!(scores(&db, &json!({"id":1002,"weights":w})).is_err());
    }
    let mut invalid = q;
    invalid["items"][0]["preview"][0]["id"] = json!(1);
    assert!(scores(&db, &invalid).is_err());
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn all_templates_and_cone_ranks() {
    let db = db();
    let root = PathBuf::from(env::var_os("STAR_TEST_DATA").unwrap());
    let directory = classic::directory(db.directory(&root).unwrap()).unwrap();
    let chars = directory["characters"].as_object().unwrap();
    assert_eq!(chars.len(), db.character_count());
    for (id, c) in chars {
        let panel = viewer_panel(&db, &c["baseline"]).unwrap();
        assert_eq!(panel["level"], 80, "{id}");
        assert_eq!(panel["training"]["levels"]["skill"], 10);
    }
    let t = db.equipment();
    for (id, r) in &t.relics {
        for k in t.relic_main_affixes[&r.main_affix_id].affixes.keys() {
            affixes(t, &[json!({"id":id,"main":k,"level":r.max_level})], true).unwrap();
        }
    }
    for (id, cone) in directory["cones"].as_object().unwrap() {
        let (owner, _) = chars
            .iter()
            .find(|(_, c)| c["path"] == cone["path"])
            .unwrap();
        for rank in 1..=5 {
            viewer_panel(&db, &json!({"id":owner,"cone":{"id":id,"rank":rank}})).unwrap();
        }
    }
}

#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn gear_search_and_joint_trials() {
    use star_application::equipment::optimize::optimize;
    let db = db();
    let doc =
        serde_json::from_str(include_str!("../../../examples/equipment.synthetic.json")).unwrap();
    let stock = import(&db, &doc).unwrap();
    let mut scene: Value =
        serde_json::from_str(include_str!("../../../examples/duo.json")).unwrap();
    scene["enemy"]["hp"] = json!(1000000);
    let mut q = json!({"build":stock["characters"]["1002"],"items":stock["relics"],"scenario":scene,"speed":141.632,"crit":40});
    let run = |v: &Value| optimize(&db, v, &|| false);
    assert!(optimize(&db, &q, &|| true).is_err());
    assert_eq!(
        run(&q).unwrap()["results"][0]["indexes"],
        json!([0, 1, 2, 3, 4, 5])
    );
    q["speed"] = json!(141.633);
    assert_eq!(run(&q).unwrap()["evaluated"], 0);
    q["speed"] = json!(0);
    q["crit"] = json!(0);
    q["cones"] = stock["cones"].clone();
    q["runs"] = json!(3);
    q["top"] = json!(3);
    q["objective"] = json!("damage");
    let original = q.clone();
    let x = run(&q).unwrap();
    assert_eq!(q, original);
    assert_eq!(x["search"]["matched"], 6);
    assert_eq!(x["search"]["groups"], 2);
    assert_eq!(x["evaluated"], 3);
    let mut indexes: Vec<_> = x["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["cone_index"].as_u64().unwrap())
        .collect();
    indexes.sort();
    assert_eq!(indexes, [0, 1, 2]);
    q["items"][0]["owner"] = json!("1105");
    assert!(run(&q).unwrap_err().contains("头部"));
    q["borrow"] = json!(true);
    run(&q).unwrap();
    q["objective"] = json!("score");
    q.as_object_mut().unwrap().remove("cones");
    q["items"] = json!(stock["relics"].as_array().unwrap()[..6]
        .iter()
        .cycle()
        .take(72)
        .collect::<Vec<_>>());
    q["width"] = json!(6);
    let x = run(&q).unwrap();
    assert_eq!(x["search"]["trimmed"], true);
    assert_eq!(x["search"]["checked"], 46656);
    assert_eq!(x["results"][0]["indexes"], json!([0, 1, 2, 3, 4, 5]));
}
