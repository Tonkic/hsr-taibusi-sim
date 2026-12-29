use super::*;
use star_engine::{Action, Fx, GAUGE};
fn job(l: &Lab, ids: &[&str]) -> Job {
    let q = json!({"period":"1037","floor":1,"scope":"upper","pin":l.extended,"teams":[ids.iter().map(|id|json!({"id":id})).collect::<Vec<_>>() ]});
    let e = l.encounter(&q).unwrap();
    let stage = e.stage(&q, 3).unwrap();
    let mut j = l.fights(&e, &stage, &q).unwrap().remove(0).job;
    for m in &mut j.waves[0].group {
        m.bars = vec![1e9];
        m.tough = 0.;
        m.speed = 0.;
        m.armor = 0.;
        m.elements = vec![];
    }
    for u in &mut j.team {
        u.card = 0;
        u.four = 0;
        u.sets.clear();
        u.regen = 1.;
        u.spd = 100.;
        u.heal = 0.;
    }
    j
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn isolated_pool_plan_and_replay() {
    let (l, _) = setup();
    let options = l.execute(Operation::Options, &json!({"model":3})).unwrap();
    assert_eq!(options["roster"].as_object().unwrap().len(), 20);
    assert_eq!(
        l.execute(Operation::Options, &json!({})).unwrap()["roster"]
            .as_object()
            .unwrap()
            .len(),
        15
    );
    let mut q = json!({"period":"1037","floor":1,"scope":"upper","teams":[[{"id":"1213"},{"id":"1306"},{"id":"1309"},{"id":"1217"}]],"budget":"fast"});
    for pin in [&l.pin, &l.legacy] {
        q["pin"] = json!(pin);
        assert!(l.execute(Operation::Run, &q).is_err());
    }
    q["pin"] = options["pin"].clone();
    let plan = l.execute(Operation::Plan, &q).unwrap();
    assert_eq!(plan["search"]["verified"], true);
    q["lines"] = plan["lines"].clone();
    q["teams"] = plan["teams"].clone();
    let r = l.execute(Operation::Run, &q).unwrap();
    assert_eq!(r["states"], plan["states"]);
    assert_eq!(r["states"][0]["spCap"], 7);
    q["edit"] = json!({"node":0,"index":0,"mode":"inspect"});
    assert_eq!(
        l.execute(Operation::Axis, &q).unwrap()["before"]["spCap"],
        7
    );
    for id in ["1213", "1306", "1309", "1217", "1222"] {
        let c = coverage(Some(&l), id, 6);
        assert_eq!(c["models"], json!([3]));
        assert_eq!(c["missingEidolons"], json!([1, 2, 4, 6]));
    }
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn points_enhancements_and_concerto() {
    let (l, _) = setup();
    let j = job(&l, &["1213", "1306", "1309"]);
    let mut s = j.open().unwrap();
    assert_eq!(s.active, Some(2));
    s.allies[2].energy = j.team[2].cap;
    s.play("1309:ult:*").unwrap();
    assert!(s.singing(2));
    assert_eq!(s.active, Some(0));
    assert!(s.choices().iter().all(|c| c.actor != 2));
    s.sp = 1;
    assert!(s.play("1213:basic2:e1").is_err());
    s.allies[0].energy = j.team[0].cap;
    s.play("1213:ult:e1").unwrap();
    assert_eq!(s.allies[0].meter, 2);
    let before = s.allies[2].energy;
    let mut fork = s.fork();
    s.play("1213:basic3:e1").unwrap();
    fork.play("1213:basic3:e1").unwrap();
    assert_eq!(s.damage, fork.damage);
    assert_eq!(s.rng, fork.rng);
    assert_eq!(s.sp, 0);
    assert_eq!(s.allies[0].meter, 0);
    assert_eq!(s.allies[2].energy, before + 2.);
    assert!(s.allies[2].damage > 0.);
    assert_eq!(s.allies[0].fx.get(Fx::Trick), 1.);
    assert_eq!(s.active, Some(1));
    s.sp = 6;
    s.allies[1].energy = j.team[1].cap;
    s.play("1306:ult:*").unwrap();
    assert_eq!(s.sp, 7);
    assert_eq!(s.allies[0].fx.get(Fx::Cipher), 0.1);
    let mut own = s.clone();
    own.allies[0].energy = j.team[0].cap;
    own.play("1306:skill:1306").unwrap();
    assert_eq!(own.allies[1].dist, GAUGE);
    let cd = s.crit_damage(1);
    s.play("1306:skill:1213").unwrap();
    assert_eq!(s.allies[0].fx.get(Fx::Dream), cd * 0.24 + 0.45);
    assert_eq!(s.active, Some(0));
    for _ in 0..20 {
        if !s.singing(2) {
            break;
        }
        let c = s
            .choices()
            .into_iter()
            .find(|c| matches!(c.action, Action::Basic | Action::Wait))
            .unwrap();
        s.play(&c.text(&j)).unwrap();
    }
    assert!(!s.singing(2));
    assert_eq!(s.allies[2].concerto_atk, 0.);
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn ward_edges_and_fuyuan_clock() {
    let (l, _) = setup();
    let j = job(&l, &["1217", "1222", "1306", "1213"]);
    let mut s = j.open().unwrap();
    assert_eq!(s.active, Some(0));
    assert_eq!(s.allies[0].meter, 0);
    for a in &mut s.allies {
        a.hp = 1.;
    }
    s.allies[2].hp = 0.;
    s.allies[3].energy = j.team[3].cap;
    s.play("1217:skill:1217").unwrap();
    assert_eq!(s.allies[0].hp, 1. + s.max_hp(0) * 0.21 + 560.);
    assert_eq!(s.allies[1].hp, 1. + s.max_hp(0) * 0.168 + 448.);
    assert_eq!(s.allies[2].hp, 0.);
    assert_eq!(s.allies[3].hp, 1.);
    s.allies[0].energy = j.team[0].cap;
    s.allies[1].energy = 0.;
    s.play("1217:ult:*").unwrap();
    assert!(s.allies[3].hp > 1.);
    assert_eq!(s.allies[1].energy, 22.);
    assert_eq!(s.allies[0].fx.get(Fx::WardAtk), 0.);
    assert_eq!(s.allies[3].energy, j.team[3].cap);
    let j = job(&l, &["1222", "1213"]);
    let mut s = j.open().unwrap();
    s.play("1222:skill:*").unwrap();
    assert_eq!(s.allies[0].meter, 3);
    assert_eq!(s.allies[0].summon, 8000.);
    s.allies[0].energy = j.team[0].cap;
    s.play("1222:ult:*").unwrap();
    assert_eq!(s.allies[0].summon, 0.);
    assert_eq!(s.enemies[0].fx.get(Fx::Befog), 0.25);
    s.play("1213:basic:e1").unwrap();
    assert_eq!(s.allies[0].meter, 2);
    assert!(s.allies[0].damage > 0.);
    for _ in 0..30 {
        if s.allies[0].meter == 0 {
            break;
        }
        let c = s
            .choices()
            .into_iter()
            .find(|c| matches!(c.action, Action::Basic | Action::Wait))
            .unwrap();
        s.play(&c.text(&j)).unwrap();
    }
    assert_eq!(s.allies[0].meter, 0);
    assert_eq!(j.team[0].resource.as_ref().unwrap().speed(0), None);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn song_ends_when_its_clock_owner_falls() {
    let (l, _) = setup();
    let mut j = job(&l, &["1309", "1213"]);
    j.team[1].taunt = 0.;
    j.waves[0].group[0].speed = 1.;
    j.waves[0].group[0].attack = 100.;
    let mut s = j.open().unwrap();
    s.allies[0].hp = 1.;
    s.enemies[0].dist = 0.;
    let mut fork = s.fork();
    for branch in [&mut s, &mut fork] {
        branch.play("1309:skill:*").unwrap();
        assert_eq!(branch.allies[0].hp, 0.);
        assert_eq!(branch.active, Some(1));
        assert_eq!(branch.allies[1].fx.get(Fx::Song), 0.);
    }
    assert!(s
        .changes
        .iter()
        .any(|c| c.kind == star_engine::Change::Depart && c.effect.key == Fx::Song));
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn rescue_break_delays_the_attacker_without_spending_a_clock_turn() {
    let (l, _) = setup();
    let mut j = job(&l, &["1222", "1213"]);
    j.team[1].taunt = 0.;
    let m = &mut j.waves[0].group[0];
    m.speed = 1.;
    m.attack = 100.;
    m.elements = vec![star_engine::Element::Fire];
    m.tough = 60.;
    let mut s = j.open().unwrap();
    s.play("1222:skill:*").unwrap();
    assert_eq!(s.active, Some(1));
    s.allies[0].hp = s.max_hp(0) * 0.5;
    s.allies[0].energy = j.team[0].cap - 1.;
    s.enemies[0].dist = 0.;
    s.enemies[0].tough = 10.;
    let av = s.av;
    s.play("1213:basic:e1").unwrap();
    assert_eq!(s.av, av);
    assert_eq!(s.breaks, 1);
    assert_eq!(s.allies[0].meter, 3);
    assert_eq!(s.allies[0].cooldown, 2.);
    assert_eq!(s.enemies[0].dist, GAUGE * 1.25);
    let before = s.allies[0].damage;
    s.allies[0].hp = s.max_hp(0) * 0.5;
    s.enemies[0].dist = 0.;
    s.play("wait").unwrap();
    assert_eq!(s.allies[0].damage, before);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn reject_stalled_concerto_before_replay() {
    use star_engine::{Event, Op};
    let (l, _) = setup();
    let valid = job(&l, &["1309"]);
    assert!(valid.open().is_ok());
    for event in [Event::SummonEnd, Event::Ult] {
        let mut bad = valid.clone();
        bad.team[0]
            .resource
            .as_mut()
            .unwrap()
            .events
            .retain(|x| x.0 != event);
        assert!(matches!(bad.open(), Err(Failure::Unsupported)));
    }
    let mut bad = valid.clone();
    let r = bad.team[0].resource.as_mut().unwrap();
    r.events = vec![(Event::Ult, Op::Set(1)), (Event::SummonEnd, Op::Set(1))];
    assert!(matches!(bad.open(), Err(Failure::Unsupported)));
    let mut bad = valid.clone();
    bad.team[0].resource.as_mut().unwrap().clock = None;
    assert!(matches!(bad.open(), Err(Failure::Unsupported)));
    bad.team[0].resource = None;
    assert!(matches!(bad.open(), Err(Failure::Unsupported)));
}
