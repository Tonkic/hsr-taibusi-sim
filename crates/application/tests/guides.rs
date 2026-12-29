use serde_json::{json, Value};
use star_application::guides::apply;
use star_application::{
    content::Roster,
    lab::{Lab, Operation},
};
use star_domain::equipment::{BuildSource, Slot};
use star_infrastructure::{catalog::Catalog, guides::load};
use std::sync::Arc;
use std::{collections::BTreeSet, env, path::PathBuf};
fn fixture() -> (Catalog, Value) {
    let db = Catalog::active(&PathBuf::from(env::var_os("STAR_TEST_DATA").unwrap())).unwrap();
    let book = load(&db).unwrap();
    (db, book)
}
fn piece(db: &Catalog, sid: &str, slot: Slot, main: &Value) -> Value {
    let t = db.tables();
    let (id, r) = t
        .relics
        .iter()
        .find(|(_, r)| r.slot == slot && r.set_id == sid && r.rarity == 5)
        .unwrap();
    let (n, _) = t.relic_main_affixes[&r.main_affix_id]
        .affixes
        .iter()
        .find(|(_, a)| main.is_null() || json!(a.property) == *main)
        .unwrap_or_else(|| panic!("{slot:?} {main}"));
    json!({"id":id,"main":n,"level":15})
}
fn outfit(db: &Catalog, m: &Value, c: usize) -> Vec<Value> {
    let mut outer = vec![];
    let mut inner = "301";
    for (s, n) in m["combinations"][c]["sets"].as_object().unwrap() {
        if s.as_str() >= "300" {
            inner = s;
        } else {
            outer.extend(std::iter::repeat_n(
                s.as_str(),
                n.as_u64().unwrap() as usize,
            ));
        }
    }
    outer.resize(4, "102");
    outer.extend([inner, inner]);
    Slot::ALL
        .iter()
        .zip(outer)
        .map(|(&slot, s)| {
            let name = json!(slot);
            let main = &m["build"]["mains"][name.as_str().unwrap()][0][0];
            json!({"item":piece(db,s,slot,main),"owner":m["id"]})
        })
        .collect()
}
fn card(db: &Catalog, m: &Value, card: &Value) -> Value {
    let path = db.definition(m["id"].as_str().unwrap()).unwrap().path;
    let id = card["id"].as_str().unwrap_or_else(|| {
        db.tables()
            .light_cones
            .iter()
            .find(|(_, v)| v.path == path)
            .unwrap()
            .0
    });
    json!({"item":{"id":id,"rank":card["rank"].as_u64().unwrap_or(1)},"owner":m["id"]})
}
#[test]
#[ignore = "verified STAR_GUIDE_FILE and frozen STAR_TEST_DATA"]
fn every_build_and_relic() {
    let (db, g) = fixture();
    let run = |q: &Value| apply(&db, None, &g, q, &|| false);
    let (mut ids, mut builds, mut branches, mut cards, mut variants) = (0, 0, 0, 0, 0);
    for p in g["profiles"].as_array().unwrap() {
        for id in p["ids"].as_array().unwrap() {
            ids += 1;
            let q = json!({"action":"preview","id":id,"build":0,"branch":0});
            let result = run(&q);
            assert_eq!(
                result.is_ok(),
                !p["builds"].as_array().unwrap().is_empty(),
                "{id}: {:?}",
                result.err()
            );
        }
        let id = &p["ids"][0];
        for (j, b) in p["builds"].as_array().unwrap().iter().enumerate() {
            builds += 1;
            cards += b["cones"].as_array().unwrap().len();
            for k in 0..b["gear"].as_array().unwrap().len() {
                branches += 1;
                let mut q = json!({"action":"preview","id":id,"build":j,"branch":k});
                let v = run(&q).unwrap();
                assert_eq!(&v["build"], b);
                let cones: Vec<_> = b["cones"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| card(&db, &v, x))
                    .collect();
                for c in 0..v["combinations"].as_array().unwrap().len() {
                    variants += 1;
                    let items = outfit(&db, &v, c);
                    let score=run(&json!({"action":"score","id":id,"build":j,"branch":k,"items":[items[2]["item"]]})).unwrap();
                    assert!(
                        score["scoring"]["pieces"][0]["main_score"]
                            .as_f64()
                            .unwrap()
                            > 5.99
                    );
                    q["action"] = json!("optimize");
                    q["combination"] = json!(c);
                    q["input"] = json!({"build":{"id":id},"items":items});
                    if !cones.is_empty() {
                        q["input"]["cones"] = json!(cones);
                    }
                    let x = run(&q).unwrap_or_else(|e| panic!("{id} {j}/{k}/{c} {e}"));
                    let o = &x["optimization"];
                    assert_eq!(
                        o["results"][0]["indexes"],
                        json!([0, 1, 2, 3, 4, 5]),
                        "{id} {j}/{k}/{c}"
                    );
                    if !cones.is_empty() {
                        assert_eq!(o["search"]["cones"], cones.len());
                    }
                    for row in o["results"][0]["targets"].as_array().unwrap() {
                        assert_eq!(row["gap"].is_null(), row["target"]["condition"] != "");
                    }
                }
            }
        }
    }
    assert_eq!((ids, builds, branches, cards), (101, 109, 111, 219));
    eprintln!("{variants} set combinations");
    assert_eq!(variants, 226);
    let items: Vec<_> = db
        .tables()
        .sets
        .keys()
        .map(|s| {
            piece(
                &db,
                s,
                if s.as_str() >= "300" {
                    Slot::Neck
                } else {
                    Slot::Body
                },
                &Value::Null,
            )
        })
        .collect();
    let retained = run(&json!({"action":"retain","items":items})).unwrap();
    let rows = retained["pieces"].as_array().unwrap();
    assert_eq!(rows.iter().filter(|r| r["covered"] == true).count(), 64);
    assert_eq!(
        rows.iter().find(|r| r["set"] == "135").unwrap()["covered"],
        false
    );
    for q in [
        json!({"action":"preview","id":"1002","build":0,"team":1}),
        json!({"action":"preview","id":"1002","build":0,"branch":2}),
        json!({"action":"team","team":0,"release":"old"}),
        json!({"action":"team","team":0,"path":"x"}),
    ] {
        assert!(run(&q).is_err());
    }
}
#[test]
#[ignore = "verified STAR_GUIDE_FILE and frozen STAR_TEST_DATA"]
fn every_team_is_a_physical_proposal() {
    let (db, g) = fixture();
    let db = Arc::new(db);
    let root = PathBuf::from(env::var_os("STAR_TEST_DATA").unwrap());
    let (archive, hash) = star_infrastructure::read_archive(&root).unwrap();
    let mut roster = Roster::compile(db.equipment(), |id, rank| db.inputs(id, rank).ok()).unwrap();
    roster
        .expand(db.equipment(), |id, rank| db.inputs(id, rank).ok())
        .unwrap();
    roster
        .model4(db.equipment(), |id, rank| db.inputs(id, rank).ok())
        .unwrap();
    let lab = Lab::new(roster, archive, db.clone(), &hash);
    let run = |q: &Value| apply(db.as_ref(), Some(&lab), &g, q, &|| false);
    let mut playable = vec![];
    let mut verified = 0;
    let mut overrides = 0;
    let mut choices = 0;
    for (t, team) in g["teams"].as_array().unwrap().iter().enumerate() {
        let mut q = json!({"action":"team","team":t,"choices":vec![json!({"branch":0});4]});
        for m in team["members"].as_array().unwrap() {
            let ids = &g["profiles"][m["profile"].as_u64().unwrap() as usize]["ids"];
            if !ids[1].is_null() {
                choices += 1;
                assert!(run(&q).is_err());
                q["protagonist"] = ids[1].clone();
            }
        }
        let v = run(&q).unwrap_or_else(|e| panic!("team {t}: {e}"));
        let mut items = vec![];
        let mut cones = vec![];
        for (i, m) in v["members"].as_array().unwrap().iter().enumerate() {
            if m["override"] == true {
                overrides += 1;
                assert_eq!(m["build"], team["members"][i]["override"]);
            }
            let mut set = outfit(&db, m, 0);
            set.reverse();
            items.extend(set);
            cones.push(card(&db, m, &m["build"]["cones"][0]));
            q["choices"][i]["combination"] = json!(0);
        }
        q["action"] = json!("allocate");
        q["input"] = json!({"items":items,"cones":cones});
        let old = q.clone();
        let a = run(&q).unwrap_or_else(|e| panic!("{t}: {e}"));
        assert_eq!(q, old);
        assert_ne!(a["missingModel2"], json!([]));
        if a["missingModel3"] == json!([]) {
            playable.push(t);
            replay_proposal(&lab, &a, 3);
        }
        assert_eq!(a["missingModel4"], json!([]), "team {t}");
        replay_proposal(&lab, &a, 4);
        verified += 1;
        let mut used = BTreeSet::new();
        let mut cards = BTreeSet::new();
        for m in a["members"].as_array().unwrap() {
            let worn = &a["allocation"]["worn"][m["id"].as_str().unwrap()];
            let card = m["equipment"]["coneIndex"].as_u64().unwrap() as usize;
            assert_eq!(worn["cone"]["id"], cones[card]["item"]["id"]);
            for (slot, x) in m["equipment"]["indexes"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                let idx = x.as_u64().unwrap();
                assert_eq!(worn["relics"][slot], items[idx as usize]["item"]);
                used.insert(idx);
            }
            cards.insert(m["equipment"]["coneIndex"].as_u64().unwrap());
        }
        assert_eq!((used.len(), cards.len()), (24, 4));
        if t == 0 {
            assert!(apply(db.as_ref(), Some(&lab), &g, &q, &|| true).is_err());
            q["input"]["borrow"] = json!(true);
            q["input"]["cones"][0]["unidentified_owner"] = json!(true);
            assert!(run(&q).is_err());
            q["input"]["unknown"] = json!(true);
            assert!(run(&q).is_ok());
            q["input"]["items"][0]["conflict"] = json!(true);
            assert!(run(&q).is_err());
        }
    }
    assert_eq!((choices, overrides), (5, 4));
    assert_eq!(playable, [38]);
    assert_eq!(verified, 59);
}

fn replay_proposal(lab: &Lab, a: &Value, model: u32) {
    let ids: Vec<_> = a["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["id"])
        .collect();
    if model == 3 {
        assert_eq!(json!(ids), json!(["1213", "1306", "1309", "1217"]));
    }
    let team: Vec<_> = ids.iter().map(|id| json!({"id":id})).collect();
    let mut q = json!({"period":"1037","floor":1,"scope":"upper","budget":"fast","equipment":"inventory","worn":a["allocation"]["worn"],"teams":[team],"pool":ids,"cap":a["allocation"]["gold"]});
    q["pin"] = lab.execute(Operation::Options, &json!({})).unwrap()["pin"].clone();
    assert!(lab.execute(Operation::Run, &q).is_err());
    q["pin"] = lab
        .execute(Operation::Options, &json!({"model":model}))
        .unwrap()["pin"]
        .clone();
    let plan = lab
        .execute(Operation::Plan, &q)
        .unwrap_or_else(|e| panic!("{ids:?}: {e:?}"));
    assert_eq!(plan["search"]["verified"], true);
    q["lines"] = plan["lines"].clone();
    let replay = lab.execute(Operation::Run, &q).unwrap();
    assert_eq!(replay["states"], plan["states"]);
    let state = &replay["states"][0];
    assert_eq!(state["gold"], a["allocation"]["gold"]);
    for (i, id) in ids.iter().enumerate() {
        let slot = &state["party"][i];
        assert_eq!(&slot["id"], *id);
        assert_eq!(
            slot["coneId"],
            q["worn"][id.as_str().unwrap()]["cone"]["id"]
        );
    }
    let steps = q["lines"][0].as_array().unwrap().len();
    if model == 3 {
        assert_eq!(steps, 16);
        assert_eq!(state["gold"], 6);
    }
    assert!(steps > 0 && steps < 640 && state["damage"].as_f64().unwrap() > 0.);
    assert_ne!(state["outcome"], "playing");
    q["edit"] = json!({"node":0,"index":steps-1,"mode":"inspect"});
    let axis = lab.execute(Operation::Axis, &q).unwrap();
    assert_eq!(axis["after"]["sp"], state["sp"]);
    if model == 3 {
        assert_eq!(axis["before"]["spCap"], 7);
    }
    if model == 4 {
        for i in 0..4 {
            assert_eq!(
                axis["after"]["party"][i]["mechanics"],
                state["party"][i]["mechanics"]
            );
        }
    }
    eprintln!(
        "guide model {model} team {}: {} gold, {steps} verified steps, {}",
        a["team"]["name"], state["gold"], state["outcome"]
    );
}
