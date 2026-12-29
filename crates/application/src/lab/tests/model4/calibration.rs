use super::*;

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn abyss_is_a_separate_final_multiplier() {
    let lab = full();
    let damage = |team: &[&str]| {
        let mut j = arena(&lab, team, 0);
        j.team[0].bonus = 0.75;
        let mut s = j.open().unwrap();
        s.play("1308:skill:e1").unwrap();
        s.allies[0].damage
    };
    let base = damage(&["1308", "1002", "1222"]);
    assert!((damage(&["1308", "1507", "1222"]) / base - 1.15).abs() < 1e-9);
    assert!((damage(&["1308", "1507", "1106"]) / base - 1.60).abs() < 1e-9);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn tempo_grants_attack_to_the_actor() {
    let mut j = arena(&full(), &["1512", "1308"], 0);
    j.team[1].atk = 4000.;
    j.team[0].atk = 1000.;
    let mut s = j.open().unwrap();
    s.play("1512:skill:*").unwrap();
    let old = s.atk(1);
    s.play("1308:basic:e1").unwrap();
    assert_eq!(s.allies[0].runtime.points, 1);
    assert!((s.atk(1) - old - s.max_hp(0) * 0.164).abs() < 1e-8);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn joy_speed_threshold_applies_to_damage() {
    let mut j = arena(&full(), &["1511", "1002"], 0);
    j.team[0].elation = 0.;
    let mut hit = |spd| {
        j.team[0].spd = spd;
        let mut s = j.open().unwrap();
        s.aha_at = None;
        s.play("1511:basic:e1").unwrap();
        s.allies[0].damage
    };
    let d = hit(124.99);
    assert!((hit(125.) / d - 2.2).abs() < 1e-9);
    assert!((hit(150.) / d - 2.5).abs() < 1e-9);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn score_converts_crit_overflow() {
    let mut j = arena(&full(), &["1506"], 0);
    j.team[0].crit = 0.8;
    let mut s = j.open().unwrap();
    s.allies[0].energy = 100.;
    assert!((s.crit(0) - 1.).abs() < 1e-9);
    assert!((s.crit_damage(0) - j.team[0].cd - 0.4).abs() < 1e-9);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn guide_cards_are_live() {
    let l = full();
    let mut q: Value = serde_json::from_str(include_str!(
        "../../../../../../tests-rust/replays/model4-1037-12-seed7-guide30.json"
    ))
    .unwrap();
    let q = &mut q["request"];
    q["lines"] = json!([[], []]);
    q["pin"] = json!(l.fourth);
    let view = l.execute(Operation::Run, q).unwrap();
    for a in view["states"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|x| x["party"].as_array().unwrap())
    {
        assert_ne!(a["coverage"]["cone"], "仅基础与静态属性", "{}", a["id"]);
    }
    let e = l.encounter(q).unwrap();
    let stage = e.stage(q, 4).unwrap();
    let f = l.fights(&e, &stage, q).unwrap();
    let mut s = f[1].job.open().unwrap();
    assert_eq!(s.active, Some(1));
    s.allies[1].energy = s.job.team[1].cap;
    let sp = s.sp;
    s.play("1512:ult:1308").unwrap();
    assert_eq!(s.sp, sp + 1);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn formation_traces_and_opening_effects() {
    let l = full();
    let j = arena(&l, &["1405", "1014"], 0);
    let a = j.open().unwrap();
    assert!((a.crit_damage(0) - j.team[0].cd - 1.4).abs() < 1e-8);
    assert!((a.crit(1) - 0.2).abs() < 1e-8);
    let j = arena(&l, &["1405", "1401", "1014"], 0);
    let a = j.open().unwrap();
    for i in 0..3 {
        assert!((a.crit_damage(i) - j.team[i].cd - 0.8).abs() < 1e-8);
    }
    let j = arena(&l, &["1314", "1414", "1313", "1402"], 0);
    let a = j.open().unwrap();
    assert_eq!(a.active, Some(0));
    assert_eq!(a.av, 50.);
    assert_eq!(a.allies[1].dist, 1000.);
    assert_eq!(a.allies[2].energy, j.team[2].cap * 0.5 + 25.);
    assert_eq!(a.allies[3].energy, j.team[3].cap * 0.5);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn rainbow_strict_speed_gate_and_crit() {
    let mut j = arena(&full(), &["1409", "1002"], 0);
    for spd in [199.99, 200., 200.01, 240.] {
        j.team[0].spd = spd;
        let a = j.open().unwrap();
        let expected = j.team[0].hp
            + if spd > 200. {
                0.2 * j.team[0].base_hp
            } else {
                0.
            };
        assert_eq!(a.crit(0), 1.);
        assert_eq!(a.max_hp(0), expected);
        assert_eq!(a.allies[0].hp, expected);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_continues_without_restarting_the_hundred_hits() {
    let mut j = arena(&full(), &["1506", "1002"], 0);
    j.team[0].spd = 200.;
    j.team[0].card = 23057;
    j.team[0].cp = vec![0.18, 0.2, 20., 3.];
    j.waves[0].group.truncate(1);
    j.waves[0].field = 1;
    j.waves[1] = j.waves[0].clone();
    let hit = |j: &Job, split: bool| {
        let mut s = j.open().unwrap();
        s.aha_at = None;
        s.allies[0].energy = 60.;
        s.play("1506:ult:*").unwrap();
        s.allies[0].runtime.loot_chance = 0.04;
        assert_eq!(s.allies[0].runtime.galaxy_basics, 0);
        s.allies[1].energy = j.team[1].cap;
        let av = s.av;
        s.play("1506:basic:e1").unwrap();
        if split {
            assert!(s.in_extra_turn(0));
            assert_eq!(s.wave, 1);
            assert_eq!(s.av, av);
            assert_eq!(s.allies[0].runtime.phase, 3);
            assert_eq!(s.allies[0].runtime.galaxy_basics, 0);
            assert!(s.choices().iter().all(|c| c.action == Action::Basic));
            s.play("1506:basic:e2").unwrap();
        }
        assert_eq!(s.allies[0].runtime.phase, 2);
        let r = &s.allies[0].runtime;
        assert_eq!(r.galaxy_basics, 1);
        assert_eq!(r.loot_chance, 0.04);
        assert_eq!(r.fixed_boxes, 3);
        assert_eq!(r.loot_rewards.iter().sum::<usize>(), 3);
        assert!(!s.in_extra_turn(0));
        (s.rng, s.punchlines, s.sp, s.allies[0].turns)
    };
    let plain = hit(&j, false);
    j.waves[0].group[0].bars = vec![1.];
    assert_eq!(hit(&j, true), plain);
}
