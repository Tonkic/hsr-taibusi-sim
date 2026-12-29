//! Numerical tests pin individual mechanics, not the optimizer's chosen line.
use super::*;
fn close(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-7, "{x} != {y}");
}
fn equipped(l: &Lab) -> Vec<Job> {
    let mut data: Value = serde_json::from_str(include_str!(
        "../../../../../../tests-rust/replays/model4-1037-12-seed7-guide30.json"
    ))
    .unwrap();
    let q = &mut data["request"];
    q["lines"] = json!([[], []]);
    assert_ne!(q["pin"], l.fourth);
    assert!(l.execute(Operation::Run, q).is_err());
    q["pin"] = json!(l.fourth);
    let e = l.encounter(q).unwrap();
    let stage = e.stage(q, 4).unwrap();
    l.fights(&e, &stage, q)
        .unwrap()
        .into_iter()
        .map(|f| f.job)
        .collect()
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn conversion_steps_and_caps() {
    let l = full();
    for (id, steps) in [
        (
            "1506",
            [(159.99, 0.), (160., 0.5), (166., 0.62), (300., 2.5)],
        ),
        (
            "1501",
            [(1999., 0.), (2099., 0.), (2100., 0.05), (4100., 0.8)],
        ),
        (
            "1503",
            [(2399., 0.), (2400., 0.32), (2599., 0.35), (6600., 1.40)],
        ),
    ] {
        let mut j = arena(&l, &[id], 0);
        for (value, expected) in steps {
            let u = &mut j.team[0];
            u.elation = 0.;
            match id {
                "1506" => u.spd = value,
                "1501" => u.atk = value,
                _ => u.armor = value,
            }
            let s = j.open().unwrap();
            close(s.elation_rating(0), expected);
        }
    }
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn chosen_ally_interactions_do_not_pass_turns() {
    let jobs = equipped(&full());
    let j = &jobs[0];
    let mut s = j.open().unwrap();
    let base = s.elation_rating(1);
    let pool = s.punchlines;
    s.active = Some(3);
    s.aha_at = None;
    s.play("1511:skill:1501").unwrap();
    assert_eq!(s.punchlines, pool + 10);
    close(s.elation_rating(1) - base, 0.2 + 0.16);
    close(s.allies[0].fx.get(Fx::ActorCd), 0.12);
    let wish = s.allies[3].energy;
    s.active = Some(1);
    assert_eq!(s.sp_cap(), 8);
    s.sp = 8;
    s.allies[1].runtime.charges = 4;
    let av = s.av;
    let ttl = s.allies[1].fx.find(Fx::DreamStage).unwrap().turns;
    for n in 1..=4 {
        s.play("1501:skill:*").unwrap();
        close(s.av, av);
        assert_eq!(s.allies[1].turns, 0);
        assert_eq!(s.sp, 8);
        close(s.allies[3].energy, wish);
        assert_eq!(s.allies[1].fx.find(Fx::DreamStage).unwrap().turns, ttl);
        close(
            s.elation_rating(1) - base,
            0.36 + if n >= 4 { 0.2 } else { 0. },
        );
    }
    s.play("1501:basic:e1").unwrap();
    assert_eq!(s.allies[1].turns, 1);
    assert_eq!(s.allies[1].runtime.phase, 0);
    assert_eq!(s.allies[1].fx.find(Fx::DreamStage).unwrap().turns, ttl - 1);
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn pearl_is_an_extra_turn_not_a_pull() {
    let jobs = equipped(&full());
    let j = &jobs[0];
    let mut s = j.open().unwrap();
    s.active = Some(2);
    s.allies[2].energy = j.team[2].cap;
    let (av, dist, score, punch, award) = (
        s.av,
        s.allies[0].dist,
        s.allies[0].energy,
        s.punchlines,
        s.award_count(0),
    );
    s.play("1503:ult:1506").unwrap();
    assert!(s.in_extra_turn(0));
    assert_eq!(s.punch_count(), punch + 60);
    assert_eq!(s.award_count(0), award + 30);
    close(s.allies[0].energy, score + 60.);
    assert!(s.play("1506:ult:*").is_err());
    assert!(s.choices().iter().all(|c| c.action != Action::Ult));
    s.play("1506:basic:e1").unwrap();
    close(s.allies[0].dist, dist);
    let before = s.allies[2].energy;
    let pool = s.punchlines;
    s.play("1506:ult:*").unwrap();
    close(s.allies[2].energy, before + 90. * j.team[2].regen);
    assert_eq!(s.punchlines, pool + 20);
    assert_eq!(s.allies[0].dist, 0.);
    assert!(!s.in_extra_turn(0));
    assert_eq!(s.punch_count(), s.punchlines);
    assert_eq!(s.award_count(0), award);
    assert_eq!(s.active, Some(2));
    close(s.av, av);
    assert_eq!(s.allies[0].turns, 0);
    let mut t = j.open().unwrap();
    t.active = Some(2);
    t.allies[2].energy = j.team[2].cap;
    t.play("1503:ult:1506").unwrap();
    t.play("1506:basic:e1").unwrap();
    close(t.allies[0].dist, dist);
    assert_eq!(t.active, Some(2));
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_e2_queues_exactly_one_at_120() {
    let l = full();
    for (rank, score, extra) in [
        (0, 100., false),
        (1, 100., false),
        (2, 99., false),
        (2, 100., true),
    ] {
        let j = arena(&l, &["1506", "1002"], rank);
        let mut s = j.open().unwrap();
        s.active = Some(1);
        s.allies[0].energy = score;
        s.play("1506:ult:*").unwrap();
        assert_eq!(s.in_extra_turn(0), extra);
        assert_eq!(s.allies[0].runtime.phase, if extra { 4 } else { 3 });
        if extra {
            s.play("1506:basic:e1").unwrap();
            assert_eq!(s.active, Some(1));
            assert_eq!(s.allies[0].runtime.phase, 3);
        }
    }
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn crimson_independent_skill_and_one_debuff_credit() {
    let l = full();
    let jobs = equipped(&l);
    let mut j = arena(&l, &["1308", "1002"], 0);
    let u = &jobs[1].team[0];
    j.team[0].card = u.card;
    j.team[0].cp = u.cp.clone();
    let mut s = j.open().unwrap();
    s.play("1308:skill:e1").unwrap();
    close(s.allies[0].energy, 7.);
    assert!(
        s.enemies
            .iter()
            .filter(|e| e.fx.get(Fx::Mirage) > 0.)
            .count()
            >= 2
    );
    s.active = Some(0);
    s.play("1308:skill:e1").unwrap();
    close(s.allies[0].energy, 9.);
    s.active = Some(0);
    s.play("1308:skill:e1").unwrap();
    assert_eq!(s.allies[0].runtime.points, 2);
    s.play("1308:ult:*").unwrap();
    close(s.allies[0].energy, 2.);
    close(s.allies[0].fx.get(Fx::ThunderCore), 0.9);
    close(s.enemies.iter().map(|e| e.fx.get(Fx::Rime)).sum(), 2.);
    assert_eq!(s.allies[0].runtime.points, 0);
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn new_voice_summon_furnace_and_echo() {
    let jobs = equipped(&full());
    let j = &jobs[1];
    let mut s = j.open().unwrap();
    for (i, u) in j.team.iter().enumerate() {
        close(s.speed(i), u.spd + u.base_spd * 0.2);
    }
    close(s.av, GAUGE * 0.3 / s.speed(1));
    s.play("1512:skill:*").unwrap();
    close(s.max_hp(1), j.team[1].hp + j.team[1].base_hp * 0.24);
    assert_eq!(s.active, Some(2));
    close(s.allies[2].energy, 140.);
    s.play("1507:skill:*").unwrap();
    for e in &s.enemies {
        close(e.fx.get(Fx::FurnaceMark), 0.3);
    }
    close(s.allies[0].energy, 6.);
    s.allies[3].energy = j.team[3].cap;
    s.play("1222:ult:*").unwrap();
    close(
        s.allies[3].energy,
        (5. + 3. * s.enemies.len().min(3) as f64) * j.team[3].regen,
    );
    for a in &s.allies {
        close(a.fx.get(Fx::Coffin), 12.);
    }
}
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn self_drain_rescue_preserves_summon() {
    let l = full();
    let jobs = equipped(&l);
    let mut j = arena(&l, &["1507", "1222", "1002"], 0);
    let u = &jobs[1].team[3];
    j.team[1].four = u.four;
    j.team[1].sets = u.sets.clone();
    let mut s = j.open().unwrap();
    s.allies[0].hp = s.max_hp(0) * 0.65;
    s.allies[1].meter = 3;
    s.allies[1].summon = 6700.;
    let av = s.av;
    s.play("1507:skill:*").unwrap();
    close(s.av, av);
    assert!(s.allies[1].healing > 0.);
    assert_eq!(s.allies[1].meter, 3);
    close(s.allies[1].summon, 6700.);
    close(s.allies[0].fx.get(Fx::Rainfall), 0.15);
    let old = s.allies[1].healing;
    s.allies[0].hp = s.max_hp(0) * 0.55;
    s.active = Some(0);
    s.play("1507:skill:*").unwrap();
    close(s.allies[1].healing, old);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn crimson_transfers_on_depart_phase_and_next_wave() {
    let l = full();
    for case in 0..3 {
        let mut j = arena(&l, &["1308", "1002"], 0);
        j.waves[0].group.truncate(if case == 0 { 2 } else { 1 });
        j.waves[0].field = j.waves[0].group.len();
        j.waves[0].group[0].bars = if case == 1 { vec![1., 1e9] } else { vec![1.] };
        if case == 0 {
            j.waves[0].group[1].bars = vec![0.8];
        }
        assert!(j.maze && j.waves.len() > 1);
        let mut s = j.open().unwrap();
        close(s.enemies[0].fx.get(Fx::Rime), 5.);
        s.active = Some(1);
        s.play("1002:basic:e1").unwrap();
        assert_eq!(s.wave, usize::from(case == 2));
        assert_eq!(s.enemies[0].phase, usize::from(case == 1));
        close(s.allies[0].energy, 5.);
        close(s.enemies.iter().map(|e| e.fx.get(Fx::Rime)).sum(), 5.);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn crimson_relocates_only_unspent_marks_between_slashes() {
    let l = full();
    let mut j = arena(&l, &["1308", "1002"], 0);
    j.waves[0].group.truncate(2);
    j.waves[0].field = 2;
    j.waves[0].group[0].bars = vec![2e10];
    let mut s = j.open().unwrap();
    for _ in 0..4 {
        s.active = Some(0);
        s.sp = 5;
        s.play("1308:skill:e1").unwrap();
    }
    close(s.enemies[0].fx.get(Fx::Rime), 9.);
    s.enemies[0].hp = 1.;
    s.play("1308:ult:*").unwrap();
    close(s.allies[0].fx.get(Fx::ThunderCore), 0.9);
    close(s.allies[0].energy, 0.);
    close(s.enemies[0].fx.get(Fx::Rime), 0.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn pearl_rejects_interrupt_and_releases_credit_on_wave_clear() {
    let mut jobs = equipped(&full());
    let j = &mut jobs[0];
    j.waves[0].group.truncate(1);
    j.waves[0].reinforcement = None; // The removed griffin owns the archer template.
    j.waves[0].hp = 1.;
    j.waves[0].group[0].bars = vec![1.];
    j.waves[0].field = 1;
    let mut s = j.open().unwrap();
    s.active = Some(2);
    for i in [1, 2] {
        s.allies[i].energy = j.team[i].cap;
    }
    s.play("1503:ult:1506").unwrap();
    let av = s.av;
    assert!(s.play("1501:ult:*").is_err());
    assert_eq!(s.wave, 0);
    assert!(s.in_extra_turn(0));
    close(s.av, av);
    assert_eq!(s.punch_count(), s.punchlines + 60);
    assert_eq!(s.award_count(0), s.allies[0].runtime.applause + 30);
    s.play("1506:basic:e1").unwrap();
    assert_eq!(s.wave, 1);
    assert!(s.ready(1));
    assert!(!s.in_extra_turn(0));
    assert_eq!(s.punch_count(), s.punchlines);
    assert_eq!(s.allies[0].turns, 0);
    assert_ne!(s.active, Some(2));
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn musicians_cash_only_at_e1_and_no_follow_energy() {
    let l = full();
    for rank in [0, 1, 2, 6] {
        let j = arena(&l, &["1512", "1002", "1105"], rank);
        let run = |bank| {
            let mut s = j.open().unwrap();
            s.active = Some(1);
            let a = &mut s.allies[0];
            a.energy = 0.;
            a.runtime.bank = bank;
            a.runtime.points = 12;
            a.runtime.charges = 3;
            a.runtime.deadline = Some(s.av + 200.);
            a.runtime.clock = Some(s.av + 1.);
            s.allies[2].dist = 200.;
            s.play("1002:basic:e1").unwrap();
            assert_eq!(s.active, Some(2));
            assert!(s.allies[0].damage > 0.);
            close(s.allies[0].energy, 0.);
            (s.allies[0].damage, s.allies[0].runtime.bank)
        };
        let (d0, b0) = run(0.);
        let (d1, b1) = run(10000.);
        // The basic before the concert adds one point, plus two at E2.
        close(
            d1 - d0,
            match rank {
                0 => 0.,
                1 => 1230.,
                _ => 1250.,
            },
        );
        close(b1 - b0, 5000.);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn pioneer_requires_a_real_debuff_from_the_wearer() {
    let l = full();
    let jobs = equipped(&l);
    let gear = &jobs[1].team[0];
    let mut j = arena(&l, &["1308", "1305", "1002"], 0);
    j.team[0].four = gear.four;
    j.team[0].sets = gear.sets.clone();
    j.team[1].hit = 10.;
    j.waves[0].group[0].bars = vec![2e10];
    let mut s = j.open().unwrap();
    let base = s.crit(0);
    close(s.enemies[0].fx.get(Fx::Rime), 5.);
    close(s.allies[0].fx.get(Fx::Pioneer), 0.);
    s.play("1308:skill:e1").unwrap();
    close(s.crit(0), base);
    s.active = Some(1);
    s.play("1305:skill:e1").unwrap();
    close(s.enemies[0].fx.get(Fx::EffectResDown), 0.1);
    close(s.crit(0), base);
    assert_eq!(s.allies[1].runtime.points, 0); // Rime does not count as a debuff.
    s.active = Some(1);
    s.sp = 5;
    s.play("1305:skill:e1").unwrap();
    assert_eq!(s.allies[1].runtime.points, 1);
    close(s.crit(1), 0.025);
    j.team[0].card = gear.card;
    j.team[0].cp = gear.cp.clone();
    let mut t = j.open().unwrap();
    t.play("1308:skill:e1").unwrap();
    close(t.crit(0) - base, 0.04);
    assert_eq!(t.allies[0].fx.find(Fx::Pioneer).unwrap().turns, 1);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn converted_stats_and_dot_caps() {
    let l = full();
    let mut j = arena(&l, &["1304", "1315", "1515"], 0);
    for (def, be, atk, rate, crit, cd, voice) in [
        (1699., 0., 2199., 0., 0., 0., 0.),
        (1700., 2., 2200., 0.02, 0.2, 1., 0.2),
        (5000., 5., 5000., 0.48, 0.3, 1.5, 2.),
    ] {
        j.team[0].armor = def;
        j.team[1].be = be;
        j.team[2].atk = atk;
        let s = j.open().unwrap();
        close(s.crit(0), rate);
        close(s.crit(1), crit);
        close(s.crit_damage(1) - j.team[1].cd, cd);
        close(s.crit_damage(2) - j.team[2].cd, voice);
    }
    let mut j = arena(&l, &["1307", "1002"], 0);
    for (hit, mult) in [(1., 1.), (1.5, 1.3), (2.2, 1.72), (4., 1.72)] {
        j.team[0].hit = hit;
        let s = j.open().unwrap();
        close(
            s.enemies[0].fx.get(Fx::Arcane),
            s.atk(0) * j.team[0].params[3][0] * mult,
        );
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn firefly_attack_conversion_crosses_super_break_gate() {
    let l = full();
    let mut j = arena(&l, &["1310", "1002"], 0);
    j.waves[0].group.truncate(1);
    j.waves[0].field = 1;
    j.waves[0].group[0].tough = 100.;
    j.team[0].be = 1.992;
    for (attack, threshold) in [(1800., false), (1809., false), (1810., true)] {
        j.team[0].atk = attack;
        let run = |j: &Job| {
            let mut s = j.open().unwrap();
            s.enemies[0].tough = 0.;
            s.allies[0].runtime.phase = 1;
            s.play("1310:skill:e1").unwrap();
            s.damage
        };
        let mut control = j.clone();
        control.team[0].trace[1][2] = 0.;
        let delta = run(&j) - run(&control);
        close(
            delta,
            if threshold {
                3767.5533 * 3. * 3. * 0.35
            } else {
                0.
            },
        );
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn pearl_cone_only_triggers_on_performance() {
    let l = full();
    let jobs = equipped(&l);
    let mut j = arena(&l, &["1503", "8009", "1002"], 0);
    let gear = &jobs[0].team[2];
    j.team[0].card = gear.card;
    j.team[0].cp = gear.cp.clone();
    j.team[1].spd = 200.;
    let mut s = j.open().unwrap();
    s.allies[1].energy = j.team[1].cap;
    s.allies[0].energy = 0.;
    s.allies[2].hp = 1.;
    assert!(s.enemies.iter().all(|e| e.fx.get(Fx::PearlMark) == 0.));
    s.play("8009:ult:1503").unwrap();
    close(s.allies[0].energy, 15.);
    close(s.allies[2].hp - 1., j.team[0].armor * 0.1);
    for e in &s.enemies {
        close(e.fx.get(Fx::PearlMark), 0.22);
        assert_eq!(e.fx.find(Fx::PearlMark).unwrap().turns, 3);
    }
    assert_eq!(s.punchlines, 7);
    assert_eq!(s.allies[1].runtime.points, 2);
}

// Regression fixtures pin a search result, not an independent in-game oracle.
#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn combat_eight_frozen_floor_twelve() {
    let l = full();
    macro_rules! fixture {
        ($suffix:literal) => {
            serde_json::from_str::<Value>(include_str!(concat!(
                "../../../../../../tests-rust/replays/model4-1037-12-seed7-guide30",
                $suffix,
                ".json"
            )))
            .unwrap()
        };
    }
    for old in [
        fixture!("-combat3"),
        fixture!("-combat3-e2"),
        fixture!("-combat7"),
        fixture!("-combat7-short"),
        fixture!("-combat7-e2"),
        fixture!("-combat7-spark"),
        fixture!("-combat7-spark-e2"),
    ] {
        assert_ne!(old["request"]["pin"], l.fourth);
        assert!(l.execute(Operation::Run, &old["request"]).is_err());
    }
    let mut shared = Value::Null;
    for (rank, upper, steps, av, damage, spark, loot, data) in [
        (
            0,
            1,
            91,
            274.0607,
            33987368.86,
            false,
            [27, 7, 12, 13, 9],
            fixture!("-combat8"),
        ),
        (
            0,
            0,
            69,
            262.7109,
            33928205.61,
            false,
            [27, 5, 10, 6, 16],
            fixture!("-combat8-short"),
        ),
        (
            2,
            0,
            103,
            162.5011,
            28236042.46,
            false,
            [21, 8, 5, 18, 6],
            fixture!("-combat8-e2"),
        ),
        (
            0,
            1,
            131,
            302.7356,
            34189639.6,
            true,
            [21, 10, 8, 12, 11],
            fixture!("-combat8-spark"),
        ),
        (
            2,
            0,
            100,
            157.3547,
            34136110.06,
            true,
            [27, 9, 10, 11, 15],
            fixture!("-combat8-spark-e2"),
        ),
    ] {
        let mut old = if spark {
            fixture!("-spark")
        } else {
            fixture!("")
        };
        for team in old["request"]["teams"].as_array_mut().unwrap() {
            for member in team.as_array_mut().unwrap() {
                assert!(member.get("variant").is_none());
                member["variant"] = json!(0);
            }
        }
        let q = &data["request"];
        assert_eq!(data["format"], "star-lab-1");
        assert_eq!(q["pin"], l.fourth);
        for k in [
            "period",
            "floor",
            "scope",
            "goal",
            "seed",
            "equipment",
            "countBy",
            "turbulence",
            "teams",
        ] {
            assert_eq!(q[k], old["request"][k], "{k}");
        }
        let mut worn = old["request"]["worn"].clone();
        for id in ["1506", "1501"] {
            worn[id]["eidolon"] = json!(rank);
        }
        assert_eq!(q["worn"], worn);
        let run = l.execute(Operation::Run, q).unwrap();
        let result = &run["result"];
        assert_eq!(result["fallen"], 0);
        assert_eq!(result["passed"], true);
        assert_eq!(result["cycles"], upper + 4);
        assert_eq!(result["gold"], 16 + 2 * rank);
        for (node, (n, rounds, eta, hp)) in
            [(steps, upper, av, 28012931.), (61, 4, 584.9031, 39790022.)]
                .into_iter()
                .enumerate()
        {
            assert_eq!(q["lines"][node].as_array().unwrap().len(), n);
            let state = &run["states"][node];
            assert_eq!(state["outcome"], "win");
            assert_eq!(state["cycles"], rounds);
            close(state["av"].as_f64().unwrap(), eta);
            let num = |key: &str| state[key].as_f64().unwrap();
            close(num("damage"), if node == 0 { damage } else { 22621521.60 });
            let actual = num("damage") - num("summonDamage") + num("recoilLoss") + num("debtLoss")
                - num("summonDebtLoss")
                - num("enemyHeal");
            assert!((actual - hp).abs() < 0.021);
            let party: f64 = state["party"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["damage"].as_f64().unwrap())
                .sum();
            assert!((party - num("damage")).abs() <= 0.03);
            if node == 1 {
                close(num("recoilLoss"), 29306986.39);
                close(num("summonDamage"), 12138485.99);
            }
            if node == 0 {
                let actual = &state["party"][0]["mechanics"]["loot"];
                for (key, count) in ["fixed", "paid", "sword", "bomb", "beans"]
                    .into_iter()
                    .zip(loot)
                {
                    assert_eq!(actual[key], count, "{key}");
                }
                close(
                    num("enemyHeal"),
                    if spark && rank == 0 { 202270.74 } else { 0. },
                );
            }
            let mut req = q.clone();
            req["edit"] = json!({"node":node,"index":n-1,"mode":"inspect"});
            let view = l.execute(Operation::Axis, &req).unwrap();
            for key in [
                "debtLoss",
                "recoilLoss",
                "summonDamage",
                "summonRecoilLoss",
                "summonDebtLoss",
                "enemyHeal",
                "spCap",
            ] {
                assert_eq!(view["after"][key], state[key]);
            }
            assert_eq!(view["after"]["sp"], state["sp"]);
            assert_eq!(
                view["after"]["effectivePunchlines"],
                state["effectivePunchlines"]
            );
            for i in 0..4 {
                assert_eq!(
                    view["after"]["party"][i]["mechanics"],
                    state["party"][i]["mechanics"]
                );
            }
        }
        if shared.is_null() {
            shared = run["states"][1].clone();
        } else {
            assert_eq!(run["states"][1], shared);
        }
    }
}
