use super::*;
use star_engine::{Action, Fx, GAUGE};
fn full() -> Lab {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let db = Catalog::active(&root).unwrap();
    let (archive, hash) = read_archive(&root).unwrap();
    let mut roster = Roster::compile(db.equipment(), |id, n| db.inputs(id, n).ok()).unwrap();
    roster
        .expand(db.equipment(), |id, n| db.inputs(id, n).ok())
        .unwrap();
    assert!(roster
        .model4(db.equipment(), |id, n| if id.as_str() == "1512" {
            None
        } else {
            db.inputs(id, n).ok()
        })
        .is_err());
    assert_eq!(roster.0.len(), 20);
    roster
        .model4(db.equipment(), |id, n| db.inputs(id, n).ok())
        .unwrap();
    Lab::new(roster, archive, Arc::new(db), &hash)
}
fn arena(l: &Lab, ids: &[&str], rank: u8) -> Job {
    let q = json!({"period":"1037","floor":1,"scope":"upper","pin":l.fourth,"pool":ids,"eidolons":{(ids[0]):rank},"teams":[ids.iter().map(|id|json!({"id":id})).collect::<Vec<_>>() ]});
    let e = l.encounter(&q).unwrap();
    let stage = e.stage(&q, 4).unwrap();
    let mut j = l.fights(&e, &stage, &q).unwrap().remove(0).job;
    for m in &mut j.waves[0].group {
        m.bars = vec![1e10];
        m.speed = 0.;
        m.armor = 0.;
        m.tough = 0.;
        m.elements = vec![];
    }
    for u in &mut j.team {
        u.card = 0;
        u.four = 0;
        u.sets.clear();
        u.regen = 1.;
        u.spd = 100.;
        u.heal = 0.;
        u.crit = 0.;
    }
    j
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn every_kit_acts_and_forks() {
    let l = full();
    let o = l.execute(Operation::Options, &json!({"model":4})).unwrap();
    assert_eq!(o["roster"].as_object().unwrap().len(), 101);
    for (model, count) in [(1, 14), (2, 15), (3, 20), (4, 101)] {
        assert_eq!(l.roster.for_model(model).as_object().unwrap().len(), count);
    }
    let mut q = json!({"pin":l.extended,"period":"1037","floor":1,"scope":"upper","teams":[[{"id":"1512"}]]});
    assert!(l.execute(Operation::Run, &q).is_err());
    q["pin"] = o["pin"].clone();
    q["auto"] = json!(true);
    assert!(matches!(
        l.execute(Operation::Plan, &q),
        Err(Invalid("自动配队最多 20 名候选，请缩小角色池"))
    ));
    let mut cases = 0;
    for id in l.roster.0.keys() {
        let ally = if id == "1002" { "1001" } else { "1002" };
        for rank in 0..=6 {
            let j = arena(&l, &[id, ally], rank);
            let mut s = j.open().unwrap();
            s.active = Some(0);
            s.allies[0].dist = 0.;
            s.allies[1].dist = GAUGE;
            s.allies[0].hp *= 0.55;
            s.allies[1].hp *= 0.55;
            s.allies[0].energy = j.team[0].cap;
            s.sp = 3;
            for act in [Action::Basic, Action::Skill, Action::Ult] {
                if id == "1213" && act == Action::Skill {
                    continue;
                }
                let Some(c) = s
                    .choices()
                    .into_iter()
                    .find(|c| c.actor == 0 && c.action == act)
                else {
                    panic!("missing {id} E{rank} {act:?}")
                };
                let cmd = c.text(&j);
                let mut live = s.clone();
                let mut branch = s.fork();
                for v in [&mut live, &mut branch] {
                    v.play(&cmd).unwrap();
                    assert!(v.damage.is_finite());
                    assert!((0..=Job::sp_cap(&j.team)).contains(&v.sp));
                }
                assert_eq!(
                    (live.damage, live.rng, live.sp, live.av, live.choices()),
                    (
                        branch.damage,
                        branch.rng,
                        branch.sp,
                        branch.av,
                        branch.choices()
                    ),
                    "{cmd}"
                );
                for (a, b) in live.allies.iter().zip(&branch.allies) {
                    assert_eq!(
                        (a.hp, a.energy, &a.runtime, &a.fx.items),
                        (b.hp, b.energy, &b.runtime, &b.fx.items),
                        "{cmd}"
                    );
                }
                assert!(
                    live.damage > s.damage
                        || live
                            .allies
                            .iter()
                            .zip(&s.allies)
                            .any(|(a, b)| a.runtime != b.runtime
                                || a.healing > b.healing
                                || a.fx.items != b.fx.items)
                        || live.punchlines != s.punchlines
                        || live
                            .enemies
                            .iter()
                            .zip(&s.enemies)
                            .any(|(a, b)| a.fx.items != b.fx.items)
                        || live.sp > s.sp
                        || live.allies[1].energy > s.allies[1].energy
                        || live.allies[0].meter != s.allies[0].meter,
                    "no action effect: {cmd}"
                );
                assert!(s.line.is_empty());
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 2114);
    eprintln!("{cases} chosen action + fork comparisons");
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn shield_counter_drain_and_costs() {
    let l = full();
    let mut j = arena(&l, &["1001", "1008"], 0);
    j.waves[0].group[0].speed = 1.;
    j.waves[0].group[0].attack = 100.;
    j.team[1].taunt = 0.;
    let mut s = j.open().unwrap();
    s.enemies[0].dist = 0.;
    // The engine prioritizes an equally ready ally over the enemy.
    s.allies[1].dist = GAUGE / 2.;
    s.allies[0].energy = 0.;
    s.play("1001:skill:1001").unwrap();
    let shield = s.allies[0].fx.get(Fx::Barrier);
    assert!(shield > 0. && shield < j.team[0].armor * 0.57 + 760.);
    let factor = 200. + 10. * f64::from(j.waves[0].group[0].level);
    let armor = j.team[0].armor;
    assert!((shield - (armor * 0.57 + 760. - 100. * factor / (factor + armor))).abs() < 1e-7);
    assert_eq!(s.allies[0].runtime.charges, 1);
    assert_eq!(s.allies[0].hp, j.team[0].hp);
    assert!(s.allies[0].damage > 0.);
    s.active = Some(1);
    s.sp = 0;
    s.play("1008:skill:e1").unwrap();
    assert_eq!(s.sp, 0);
    assert!((s.allies[1].hp - j.team[1].hp * 0.85).abs() < 1e-7);
    let j = arena(&l, &["1015"], 0);
    let mut s = j.open().unwrap();
    s.sp = 1;
    assert!(s.play("1015:skill:e1").is_err());
    s.sp = 4;
    s.play("1015:skill:e1").unwrap();
    assert_eq!(s.sp, 2);
    assert_eq!(s.allies[0].dist, 0.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn gauges_charge_from_their_own_events() {
    let l = full();
    let j = arena(&l, &["1202", "1220", "1308", "1407"], 0);
    let mut s = j.open().unwrap();
    assert_eq!(
        (s.allies[1].energy, s.allies[2].energy, s.allies[3].energy),
        (3., 5., 10200.)
    );
    s.allies[0].energy = j.team[0].cap;
    s.play("1202:ult:1407").unwrap();
    assert_eq!(s.allies[3].energy, 10200.);
    s.play("1202:basic:e1").unwrap();
    assert!(s.allies[1].damage > 0.);
    assert_eq!(s.allies[1].energy, 4.);
    let j = arena(&l, &["1415", "1002"], 0);
    let mut s = j.open().unwrap();
    s.allies[0].energy = 23.;
    assert!(!s.ready(0));
    s.allies[0].energy = 24.;
    s.play("1415:ult:*").unwrap();
    assert_eq!(s.allies[0].energy, 12.);
    assert!(s.ready(0));
    s.play("1415:ult:*").unwrap();
    assert_eq!(s.allies[0].energy, 0.);
    assert!(s.damage > 0.);
    let j = arena(&l, &["1407", "1008"], 0);
    let mut s = j.open().unwrap();
    s.sp = 0;
    s.play("1407:skill:e1").unwrap();
    let loss: f64 = (0..2).map(|i| j.team[i].hp - s.allies[i].hp).sum();
    assert!((s.allies[0].energy - 10200. - loss).abs() < 1e-7);
    let j = arena(&l, &["1308", "1218"], 0);
    let mut s = j.open().unwrap();
    s.play("1308:skill:e1").unwrap();
    assert_eq!(s.allies[0].energy, 6.);
    s.play("1218:skill:e1").unwrap();
    assert_eq!(s.allies[0].energy, 7.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn clocks_end_and_attacks_resume() {
    let l = full();
    let j = arena(&l, &["1408", "1002"], 0);
    let mut s = j.open().unwrap();
    assert_eq!(s.allies[0].energy, 1.);
    let av = s.av;
    s.allies[0].energy = 12.;
    s.play("1408:ult:*").unwrap();
    assert!(s.damage > 0. && s.av > av);
    assert_eq!(s.allies[0].runtime.phase, 0);
    assert!(!s.paused(1));
    assert_eq!(s.allies[0].energy, 3.);
    let j = arena(&l, &["1512", "1002"], 0);
    let mut s = j.open().unwrap();
    for n in 1..=3 {
        s.active = Some(0);
        s.allies[1].dist = 0.;
        s.allies[0].energy = 0.;
        s.play("1512:skill:*").unwrap();
        assert_eq!(s.allies[0].runtime.charges, n);
        assert_eq!(s.allies[0].runtime.points, 6 * (n - 1));
    }
    assert!(s.paused(0));
    let until = s.allies[0].runtime.deadline.unwrap();
    assert!((until - s.av - GAUGE / 140.).abs() < 1e-8);
    s.play("1002:basic:e1").unwrap();
    assert!(s.allies[0].damage > 0.);
    let j = arena(&l, &["1402", "1002"], 0);
    let mut s = j.open().unwrap();
    s.play("1402:skill:*").unwrap();
    assert!(s.allies[0].runtime.clock.is_some());
    s.allies[0].energy = j.team[0].cap;
    s.play("1402:ult:*").unwrap();
    let limit = s.allies[0].runtime.deadline.unwrap();
    for _ in 0..8 {
        if s.av >= limit && s.allies[0].runtime.deadline.is_none() {
            break;
        }
        let cmd = s
            .choices()
            .into_iter()
            .find(|c| matches!(c.action, Action::Basic | Action::Wait))
            .unwrap()
            .text(&j);
        s.play(&cmd).unwrap();
    }
    assert!(s.allies[0].runtime.clock.is_none() && s.allies[0].runtime.deadline.is_none());
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn elation_is_not_an_attack_multiplier() {
    let l = full();
    let mut j = arena(&l, &["1511"], 0);
    let run = |j: &Job| {
        let mut s = j.open().unwrap();
        s.aha_at = None;
        let before = s.damage;
        s.play("1511:basic:e1").unwrap();
        s.damage - before
    };
    j.team[0].elation = 0.;
    let d = run(&j);
    assert!(d > 0.);
    j.team[0].atk *= 3.;
    j.team[0].bonus += 1.;
    assert_eq!(run(&j), d);
    j.team[0].elation = 0.5;
    assert!((run(&j) - 1.5 * d).abs() < 1e-7);
    let j = arena(&l, &["1502", "1002"], 0);
    let mut s = j.open().unwrap();
    s.allies[0].energy = j.team[0].cap;
    let pool = s.punchlines;
    let old = s.allies[0].runtime.applause;
    s.play("1502:ult:*").unwrap();
    assert_eq!(s.punchlines, pool + 5);
    assert_eq!(s.allies[0].runtime.applause, old + 20);
    let hit = s.damage;
    assert!(hit > 0.);
    s.play("1502:basic:e1").unwrap();
    s.play("1002:basic:e1").unwrap();
    assert!(s.damage > hit);
    assert_eq!(s.punchlines, 0);
    assert!(s.aha_at.is_none());
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn detonation_superbreak_and_one_revive() {
    let l = full();
    let mut j = arena(&l, &["1005", "1002"], 0);
    j.team[0].hit = 10.;
    let mut s = j.open().unwrap();
    s.allies[0].energy = j.team[0].cap;
    s.play("1005:ult:*").unwrap();
    let shock = s.enemies[0].fx.get(Fx::Shock);
    assert!(shock > 0.);
    let mut no_dot = s.clone();
    no_dot.enemies[0].fx.items.retain(|e| e.key != Fx::Shock);
    s.play("1005:skill:e1").unwrap();
    no_dot.play("1005:skill:e1").unwrap();
    assert!((s.damage - no_dot.damage - shock * 0.75).abs() < 1e-7);
    let mut j = arena(&l, &["8005", "1002"], 0);
    j.waves[0].group[0].tough = 60.;
    let mut s = j.open().unwrap();
    s.allies[0].energy = j.team[0].cap;
    s.play("8005:ult:*").unwrap();
    s.enemies[0].tough = 0.;
    let mut plain = s.clone();
    plain.allies[0].fx.items.retain(|e| e.key != Fx::SuperBreak);
    s.play("8005:basic:e1").unwrap();
    plain.play("8005:basic:e1").unwrap();
    assert!(s.damage > plain.damage);
    let mut j = arena(&l, &["1104"], 0);
    j.waves[0].group[0].speed = 1.;
    j.waves[0].group[0].attack = 1e9;
    let mut s = j.open().unwrap();
    for n in 0..2 {
        s.allies[0].energy = 0.;
        s.enemies[0].dist = 0.;
        s.play("1104:basic:e1").unwrap();
        assert!(s.allies[0].runtime.revived);
        assert_eq!(s.allies[0].hp, if n == 0 { j.team[0].hp / 2. } else { 0. });
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn every_member_acts_from_natural_opening() {
    let l = full();
    let mut total = 0;
    for id in l.roster.0.keys() {
        let ally = if id == "1105" { "1217" } else { "1105" };
        let mut q = json!({"period":"1037","floor":1,"scope":"upper","pin":l.fourth,"pool":[id,ally],"teams":[[{"id":id},{"id":ally}]],"budget":"fast"});
        let plan = l
            .execute(Operation::Plan, &q)
            .unwrap_or_else(|e| panic!("{id} plan: {e:?}"));
        assert_eq!(plan["search"]["verified"], true, "{id}");
        let line = plan["lines"][0].as_array().unwrap();
        assert!(
            line.len() < 640
                && line
                    .iter()
                    .any(|v| v.as_str().unwrap().starts_with(&format!("{id}:"))),
            "{id} did not act: {line:?}"
        );
        q["lines"] = plan["lines"].clone();
        q["teams"] = plan["teams"].clone();
        let replay = l
            .execute(Operation::Run, &q)
            .unwrap_or_else(|e| panic!("{id} run: {e:?}"));
        assert_eq!(plan["states"], replay["states"], "{id}");
        assert_ne!(replay["states"][0]["outcome"], "playing", "{id}");
        total += 1;
    }
    assert_eq!(total, 101);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn field_rescue_and_companion_credit() {
    let l = full();
    let mut j = arena(&l, &["1507", "1002"], 0);
    j.waves[0].group[0].speed = 1.;
    j.waves[0].group[0].attack = 1e9;
    j.team[1].taunt = 0.;
    let mut s = j.open().unwrap();
    assert_eq!(s.allies[0].energy, 120.);
    s.allies[0].energy = 160.;
    let mut overflow = s.clone();
    assert_eq!(j.team[0].cap, 240.);
    overflow.allies[0].energy = j.team[0].cap;
    overflow.play("1507:ult:*").unwrap();
    assert_eq!(overflow.allies[0].energy, 85.);
    s.play("1507:ult:*").unwrap();
    assert!(s.allies[0].runtime.deadline.is_some());
    s.enemies[0].dist = 0.;
    s.allies[1].dist = GAUGE / 2.;
    s.play("1507:basic:e1").unwrap();
    assert_eq!(s.allies[0].hp, j.team[0].hp / 2.);
    assert!(s.allies[0].runtime.revived);
    assert_eq!(s.allies[0].runtime.deadline, None);
    assert_eq!(s.allies[0].fx.get(Fx::Grit), 0.);
    let j = arena(&l, &["8008", "1002"], 0);
    let mut s = j.open().unwrap();
    s.play("8008:skill:*").unwrap();
    assert_eq!(s.allies[0].runtime.points, 93);
    assert!(s.allies[0].runtime.clock.is_some());
    let j = arena(&l, &["1409", "1002"], 0);
    let mut s = j.open().unwrap();
    s.allies[1].hp -= 500.;
    s.play("1409:skill:*").unwrap();
    assert_eq!(s.allies[0].runtime.clock, None);
    assert_eq!(s.allies[0].runtime.charges, 1);
    assert_eq!(s.allies[0].runtime.bank, s.allies[0].healing);
    assert!(s.allies[0].runtime.bank > 0.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn rejects_mixed_identity_at_nonzero_rank() {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let db = Catalog::active(&root).unwrap();
    let mut roster = Roster::compile(db.equipment(), |id, n| db.inputs(id, n).ok()).unwrap();
    roster
        .expand(db.equipment(), |id, n| db.inputs(id, n).ok())
        .unwrap();
    let wrong = "1004".to_string().try_into().unwrap();
    let result = roster.model4(db.equipment(), |id, n| {
        db.inputs(
            if id.as_str() == "1001" && n.get() == 1 {
                &wrong
            } else {
                id
            },
            n,
        )
        .ok()
    });
    assert!(result.is_err());
    assert_eq!(roster.0.len(), 20);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn inventory_defaults_to_fixed_members_only() {
    let l = full();
    let mut q = json!({"pin":l.fourth,"period":"1037","scope":"upper","floor":1,"equipment":"inventory","teams":[[{"id":"1001"},{"id":"1002"}]],"worn":{"1001":{"id":"1001"},"1002":{"id":"1002"}},"budget":"fast"});
    let mut explicit = q.clone();
    explicit["pool"] = json!(["1001", "1002"]);
    let opening = l.execute(Operation::Run, &explicit).unwrap();
    assert_eq!(l.execute(Operation::Run, &q).unwrap(), opening);
    let plan = l.execute(Operation::Plan, &q).unwrap();
    assert_eq!(plan["search"]["verified"], true);
    q["lines"] = plan["lines"].clone();
    assert_eq!(
        l.execute(Operation::Run, &q).unwrap()["states"],
        plan["states"]
    );
    q["edit"] = json!({"node":0,"index":0,"mode":"inspect"});
    assert!(l.execute(Operation::Axis, &q).is_ok());
    explicit["pool"] = json!(["1001", "1002", "1004"]);
    assert_eq!(
        l.execute(Operation::Run, &explicit),
        Err(Invalid("缺少所选角色的库存记录"))
    );
    q["worn"].as_object_mut().unwrap().remove("1001");
    assert_eq!(
        l.execute(Operation::Run, &q),
        Err(Invalid("缺少所选角色的库存记录"))
    );
}

mod calibration;

mod combat_two;
mod trigger_limits;
mod wish;
