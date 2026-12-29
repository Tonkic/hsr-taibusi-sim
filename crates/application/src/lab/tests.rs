mod expanded;
mod frames;
mod model4;
use super::*;
use star_infrastructure::{catalog::Catalog, read_archive};
fn setup() -> (Lab, Value) {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let db = Catalog::active(&root).unwrap();
    let (archive, hash) = read_archive(&root).unwrap();
    let mut roster = Roster::compile(db.equipment(), |id, rank| db.inputs(id, rank).ok()).unwrap();
    roster
        .expand(db.equipment(), |id, rank| db.inputs(id, rank).ok())
        .unwrap();
    let fixtures: Value =
        serde_json::from_str(include_str!("../../../../contracts/v1/examples/demo.json")).unwrap();
    (
        Lab::new(roster, archive, Arc::new(db), &hash),
        fixtures["cases"][2]["body"].clone(),
    )
}
fn frame(s: &State<'_>, v: &Value) {
    assert_eq!(s.av, v["av"].as_f64().unwrap());
    assert_eq!(s.rng, v["rng"]);
    assert_eq!(s.sp, v["sp"]);
    assert_eq!(s.stacks, v["stacks"]);
    for (i, a) in s.allies.iter().enumerate() {
        let row = &v["party"][i];
        for (j, x) in [
            (0, a.hp),
            (1, a.energy),
            (2, a.dist),
            (3, a.turns as f64),
            (4, a.charge as f64),
            (5, a.cooldown),
            (6, a.penetration),
            (8, a.damage),
        ] {
            assert_eq!(x, row[j].as_f64().unwrap(), "party[{i}][{j}]");
        }
        assert_eq!(v["runtime"][i][3], a.used);
    }
    for (i, e) in s.enemies.iter().enumerate() {
        let row = &v["enemies"][i];
        for (j, x) in [(2, e.hp), (3, e.tough), (4, e.dist)] {
            assert_eq!(x, row[j].as_f64().unwrap(), "enemies[{i}][{j}]");
        }
        assert_eq!(row[5], e.crossed);
    }
    assert_eq!(s.damage, v["damage"].as_f64().unwrap());
    assert_eq!(s.progress(), v["progress"].as_f64().unwrap());
    assert_eq!(json!(s.active.map(|i| &s.job.team[i].id)), v["active"]);
    assert_eq!(
        json!(s
            .choices()
            .iter()
            .map(|c| c.text(s.job))
            .collect::<Vec<_>>()),
        v["choices"]
    );
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn unrounded_decisions() {
    let (lab, mut q) = setup();
    let data: Value = serde_json::from_str(include_str!(
        "../../../../tests-rust/baseline/decisions.json"
    ))
    .unwrap();
    for (case, seed, cmd) in [
        ("step", 7, "1202:basic:e1"),
        ("targetOnly", 7, "1202:basic:e2"),
        ("seed19", 19, "1202:basic:e2"),
    ] {
        q["seed"] = seed.into();
        let encounter = lab.encounter(&q).unwrap();
        let stage = encounter.stage(&q, 2).unwrap();
        for (side, fight) in lab
            .fights(&encounter, &stage, &q)
            .unwrap()
            .iter()
            .enumerate()
        {
            let start = fight.job.open().unwrap();
            let expected = &data[case][side];
            frame(&start, &expected[0]);
            if side == 0 {
                let mut branch = start.fork();
                branch.play(cmd).unwrap();
                frame(&branch, &expected[1]);
                frame(&start, &expected[0]);
            }
        }
    }
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn variants_and_rejection() {
    let (lab, base) = setup();
    for (seed, side, cmd, damage) in [
        (638, 0, "1202:basic:e3", 10732.59),
        (37, 1, "1206:basic:e2", 2969.11),
        (2048, 0, "1202:basic:e1", 2248.85),
        (7, 0, "1202:skill:1013", 0.),
        (7, 1, "1206:skill:e2", 9761.55),
    ] {
        let mut q = base.clone();
        q["seed"] = seed.into();
        q["lines"] = json!([[], []]);
        q["lines"][side] = json!([cmd]);
        q["edit"] = json!({"node":side,"index":0});
        let r = lab.execute(Operation::Axis, &q).unwrap();
        assert_eq!(r["damage"], damage);
        if cmd == "1202:skill:1013" {
            assert_eq!(
                r["effects"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["key"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                ["atk", "blessing", "traceSpeed"]
            );
        }
        if cmd == "1206:skill:e2" {
            assert_eq!(r["resourceChanges"][0]["after"], 1);
        }
    }
    for (k, v) in [
        ("seed", json!(true)),
        ("floor", json!(1.0)),
        ("lines", json!([[]])),
        ("pool", json!(["1002", "1002"])),
        ("eidolons", json!({"1202":7})),
    ] {
        let mut q = base.clone();
        q[k] = v;
        assert!(matches!(lab.execute(Operation::Run, &q), Err(Invalid(_))));
    }
    let mut q = base.clone();
    q["edit"] = json!({"node":1,"index":0});
    assert!(matches!(lab.execute(Operation::Axis, &q), Err(Invalid(_))));
    q["teams"][1][0]["id"] = "1002".into();
    assert!(matches!(lab.execute(Operation::Run, &q), Err(Invalid(_))));
    for (field, value, message) in [
        ("equipment", "unknown", "未知配装来源"),
        ("scope", "third", "该分期与层数没有星启节点 3"),
        ("goal", "bonus", "额外目标仅适用于星启三队整关"),
    ] {
        let mut q = base.clone();
        q[field] = value.into();
        assert_eq!(lab.execute(Operation::Run, &q), Err(Invalid(message)));
    }
    let mut q = base.clone();
    q["equipment"] = "inventory".into();
    assert_eq!(
        lab.execute(Operation::Run, &q),
        Err(Invalid("缺少所选角色的库存记录"))
    );
    let mut q = json!({"pin":lab.pin,"period":"3023","floor":4,"blessings":{"0":"气涌如山"}});
    assert!(lab.execute(Operation::Options, &q).is_ok());
    q["blessings"]["0"] = "博弈战场".into();
    assert_eq!(
        lab.execute(Operation::Options, &q),
        Err(Invalid("该节点不支持此增益"))
    );
    q["blessings"]["0"] = "气涌如山".into();
    q["pin"] = json!(lab.legacy);
    assert_eq!(
        lab.execute(Operation::Options, &q),
        Err(Invalid("该节点不支持此增益"))
    );
    let mut q = base;
    q["lines"][0] = json!(["1202:basic:e1", "1002:basic:e1"]);
    let result = lab.execute(Operation::Run, &q).unwrap();
    assert_eq!(result["states"][0]["commands"], q["lines"][0]);
    q["edit"] = json!({"node":0,"index":1});
    let inspect = lab.execute(Operation::Axis, &q).unwrap();
    assert_eq!(inspect["before"]["sp"], 4);
    q["lines"][0].as_array_mut().unwrap().push(json!("invalid"));
    assert_eq!(lab.execute(Operation::Axis, &q), Err(Illegal(3)));
}

#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn planning_and_replay() {
    let (lab, base) = setup();
    let mut teams = base["teams"].clone();
    teams
        .as_array_mut()
        .unwrap()
        .push(json!([{"id":"1102"},{"id":"1009"},{"id":"1109"},{"id":"1003"}]));
    let repeats = if std::env::var_os("STAR_BENCH").is_some() {
        6
    } else {
        1
    };
    for (period, floor, expanded, steps) in [
        ("1037", 12, 4829, [501, 0, 0]),
        ("2028", 4, 3048, [53, 57, 43]),
        ("3023", 4, 5400, [282, 308, 199]),
    ] {
        let mut q = json!({"pin":lab.pin,"scope":"triple","period":period,"floor":floor,"teams":teams,"goal":"stars","seed":7,"budget":"fast"});
        let mut times = vec![];
        for i in 0..repeats {
            let start = std::time::Instant::now();
            let plan = lab.execute(Operation::Plan, &q).unwrap();
            if i > 0 {
                times.push(start.elapsed().as_micros())
            }
            assert_eq!(plan["search"]["expanded"], expanded);
            assert_eq!(plan["search"]["localTrials"], 24);
            assert_eq!(plan["search"]["verified"], true);
            assert_eq!(plan["result"]["passed"], false);
            for (line, n) in array(&plan["lines"]).unwrap().iter().zip(steps) {
                assert_eq!(array(line).unwrap().len(), n);
            }
            q["lines"] = plan["lines"].clone();
            let rerun = lab.execute(Operation::Run, &q).unwrap();
            assert_eq!(rerun["states"], plan["states"]);
            assert_eq!(rerun["result"], plan["result"]);
            q.as_object_mut().unwrap().remove("lines");
        }
        if !times.is_empty() {
            times.sort();
            println!("{period} fast median {} us, samples {times:?}", times[2]);
        }
    }
    let mut q = base.clone();
    q["budget"] = "fast".into();
    let p = lab.execute(Operation::Plan, &q).unwrap();
    assert_eq!(p["lines"][0][0], base["lines"][0][0]);
    q["lines"] = p["lines"].clone();
    q["edit"] = json!({"mode":"insert","node":0,"index":0,"command":"1202:basic:e1"});
    assert_eq!(
        lab.execute(Operation::Axis, &q),
        Err(Invalid("只有终结技可以插入"))
    );
    q["edit"] = json!({"mode":"optimize","node":0,"index":1,"budget":"fast"});
    let before = q.clone();
    let edit = lab.execute(Operation::Axis, &q).unwrap();
    assert_eq!(q, before);
    assert_eq!(edit["lines"][1], q["lines"][1]);
    assert_eq!(edit["lines"][0][0], q["lines"][0][0]);
    q["auto"] = true.into();
    assert!(matches!(lab.execute(Operation::Plan, &q), Err(Invalid(_))));
    q["lines"] = json!([]);
    q["cap"] = 0.into();
    let auto = lab.execute(Operation::Plan, &q).unwrap();
    let mut used = BTreeSet::new();
    for group in array(&auto["teams"]).unwrap() {
        for a in array(group).unwrap() {
            assert!(used.insert(a["id"].as_str().unwrap()));
        }
    }
    assert_eq!(auto["result"]["gold"], 0);
}

#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn physical_tiers_and_replay() {
    let (lab, base) = setup();
    let mut teams = base["teams"].clone();
    teams
        .as_array_mut()
        .unwrap()
        .push(json!([{"id":"1102"},{"id":"1009"},{"id":"1109"},{"id":"1003"}]));
    let mut ids = vec![];
    let mut worn = json!({});
    let mut items = vec![];
    let mut cones = vec![];
    for t in array(&teams).unwrap() {
        for p in array(t).unwrap() {
            let id = p["id"].as_str().unwrap();
            ids.push(id);
            let gear = &lab.roster.0[id].public[0]["loadout"];
            worn[id] = json!({"id":id,"eidolon":if id=="1003" {5}else{0}});
            for item in array(&gear["relics"]).unwrap() {
                items.push(json!({"item":item}));
            }
            cones.push(json!({"item":gear["cone"]}));
        }
    }
    let mut extra = lab.roster.0["1002"].public[1]["loadout"]["cone"].clone();
    extra["rank"] = 3.into();
    cones.push(json!({"item":extra,"unidentified_owner":true}));
    let mut q = json!({"pin":lab.pin,"period":"1037","floor":12,"scope":"triple","goal":"stars","budget":"fast","teams":teams,"pool":ids,"worn":worn,"items":items,"cones":cones,"equipment":"inventory","cap":10});
    assert_eq!(
        lab.execute_controlled(Operation::Allocate, &q, &|| true),
        Err(Unsupported)
    );
    assert_eq!(
        array(&lab.execute(Operation::Allocate, &q).unwrap()["variants"])
            .unwrap()
            .len(),
        1
    );
    q["unknown"] = true.into();
    q["countBy"] = "copy".into();
    let original = q.clone();
    let allocation = lab.execute(Operation::Allocate, &q).unwrap();
    assert_eq!(original, q);
    let tiers = array(&allocation["variants"]).unwrap();
    assert_eq!(tiers.len(), 2);
    for (tier, gold) in tiers.iter().zip([7, 10]) {
        for v in std::iter::once(tier).chain(array(&tier["alternatives"]).unwrap()) {
            let mut cards = BTreeSet::new();
            let mut relics = BTreeSet::new();
            for m in array(&v["members"]).unwrap() {
                assert!(cards.insert(m["cone"].as_u64().unwrap()));
                for j in array(&m["relics"]).unwrap() {
                    assert!(relics.insert(j.as_u64().unwrap()));
                }
            }
            assert_eq!((cards.len(), relics.len()), (12, 72));
            assert_eq!(v["gold"], gold);
            let mut accepted = q.clone();
            accepted["worn"] = v["worn"].clone();
            assert_eq!(
                lab.execute(Operation::Run, &accepted).unwrap()["result"]["gold"],
                gold
            );
        }
    }
    let mut request = q.clone();
    request["worn"] = tiers[1]["worn"].clone();
    let plan = lab.execute(Operation::Plan, &request).unwrap();
    request["lines"] = plan["lines"].clone();
    assert_eq!(
        plan["states"],
        lab.execute(Operation::Run, &request).unwrap()["states"]
    );
    q["cones"][12]["conflict"] = true.into();
    q["borrow"] = true.into();
    assert_eq!(
        array(&lab.execute(Operation::Allocate, &q).unwrap()["variants"])
            .unwrap()
            .len(),
        1
    );
    q["items"][0]["owner"] = "1101".into();
    q["items"][0]["unidentified_owner"] = true.into();
    for (a, b) in [(false, true), (true, false)] {
        q["borrow"] = a.into();
        q["unknown"] = b.into();
        assert_eq!(
            lab.execute(Operation::Allocate, &q),
            Err(Invalid("缺少可独占的六部位遗器，请调整队伍或借用范围"))
        );
    }
    q["pool"][0] = "1204".into();
    q["pin"] = json!(lab.legacy);
    assert_eq!(
        lab.execute(Operation::Run, &q),
        Err(Invalid("旧版推演不支持该角色或星魂配置"))
    );
}
