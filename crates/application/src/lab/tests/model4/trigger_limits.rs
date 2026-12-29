//! Event boundaries: a point, an action and a turn are different clocks.
use super::*;
fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn wrath_follow_threshold_cost_and_deadline() {
    let l = full();
    for (rank, threshold) in [(0, 9), (1, 9), (2, 7)] {
        let j = arena(&l, &["1507", "1002", "1105"], rank);
        for (points, health, fire) in [
            (threshold - 2, 1000., false),
            (threshold - 1, 1., false),
            (threshold - 1, 1000., true),
        ] {
            let mut s = j.open().unwrap();
            s.active = Some(1);
            let until = s.av + 100.;
            let full = s.max_hp(0);
            let a = &mut s.allies[0];
            a.energy = 0.;
            a.hp = health;
            a.runtime.deadline = Some(until);
            a.runtime.points = points;
            s.play("1002:basic:e1").unwrap();
            let a = &s.allies[0];
            assert_eq!(a.damage > 0., fire);
            near(a.energy, if fire { 55. } else { 0. });
            near(
                a.hp,
                if fire {
                    (health - 0.1 * full).max(1.)
                } else {
                    health
                },
            );
            near(
                a.runtime.deadline.unwrap(),
                until + if fire && rank >= 1 { 1500. / 70. } else { 0. },
            );
        }
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_boxes_accept_thrill_as_sp_but_require_live_award() {
    let l = full();
    let mut j = arena(&l, &["1506", "1501", "1502"], 0);
    j.team[1].params[1][1] = 0.;
    for (ult, award, free, trigger) in [
        (false, true, false, false),
        (true, false, false, false),
        (true, true, true, true),
        (true, true, false, true),
    ] {
        let mut s = j.open().unwrap();
        s.active = Some(1);
        s.sp = 3;
        if ult {
            s.allies[0].energy = 60.;
            s.play("1506:ult:*").unwrap();
        }
        if !award {
            s.allies[0].runtime.applause = 0;
            s.allies[0].runtime.awards.clear();
        }
        s.allies[1].runtime.charges = usize::from(free);
        let old = s.allies[0].damage;
        let av = s.av;
        s.play("1501:skill:*").unwrap();
        near(s.av, av);
        if free {
            assert!(s.sp >= 3);
            assert_eq!(s.allies[1].runtime.charges, 0);
        }
        assert_eq!(s.allies[0].damage > old, trigger);
        near(
            s.allies[0].runtime.loot_chance,
            if trigger {
                0.2
            } else if ult {
                1.
            } else {
                0.
            },
        );
        if trigger {
            let public = s.punchlines;
            s.allies[2].energy = j.team[2].cap;
            s.play("1502:ult:*").unwrap();
            near(s.allies[0].runtime.loot_chance, 1.);
            assert_eq!(s.punchlines, public + 5);
        }
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_split_loot_rewards_and_probability_decay() {
    let l = full();
    let mut j = arena(&l, &["1506", "1501"], 0);
    j.team[1].spd = 180.; // Act before the first show grants free interactions.
    j.team[1].params[1][1] = 0.;
    j.team[0].crit = -1.;
    j.team[0].elation = 0.;
    // Separate probability decay from sword damage; both equal 0.2 in S1 data.
    j.team[0].params[2][3] = 0.;
    j.team[0].params[2][4] = 0.25;
    for count in [2, 1] {
        j.waves[0].group.truncate(count);
        j.waves[0].field = count;
        let mut outcomes = [false; 3];
        for seed in 0..32 {
            let mut s = j.open().unwrap();
            s.active = Some(1);
            s.sp = 3;
            s.allies[0].energy = 60.;
            s.play("1506:ult:*").unwrap();
            let start = s.punchlines;
            let p = s.award_count(0) as f64;
            let expected = 7535.1066 * 0.9 * (1. + 5. * p / (p + 240.)) * 0.8;
            s.rng = seed;
            s.play("1501:skill:*").unwrap();
            let kind = match (s.sp, s.punchlines - start) {
                (2, 1) => 0,
                (4, 1) => 1,
                (2, 4) => 2,
                x => panic!("invalid box reward {x:?}"),
            };
            outcomes[kind] = true;
            near(
                s.allies[0].damage,
                expected * if kind == 0 { 1.25 } else { 1. },
            );
            if kind != 0 {
                for e in &s.enemies {
                    assert!((1e10 - e.hp - expected / count as f64).abs() < 1e-5);
                }
            }
            let old = s.allies[0].damage;
            s.play("1501:skill:*").unwrap();
            near(s.allies[0].damage, old);
        }
        assert_eq!(outcomes, [true; 3]);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_consumes_each_point_of_one_skill() {
    let l = full();
    let mut j = arena(&l, &["1506", "1015", "1002"], 0);
    let mut outcomes = [false; 2];
    j.team[0].params[2][3] = 0.5;
    for seed in 0..64 {
        let mut s = j.open().unwrap();
        s.active = Some(1);
        s.sp = 5;
        s.allies[0].energy = 60.;
        s.play("1506:ult:*").unwrap();
        s.rng = seed;
        s.play("1015:skill:e1").unwrap();
        match s.allies[0].runtime.loot_chance {
            0.5 => outcomes[0] = true,
            0.25 => outcomes[1] = true,
            x => panic!("unexpected chance {x}"),
        }
    }
    assert_eq!(outcomes, [true, true]);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn stream_pity_survives_the_basic() {
    let l = full();
    let mut j = arena(&l, &["1501", "1002"], 0);
    j.team[0].params[1][1] = 0.;
    let mut s = j.open().unwrap();
    s.aha_at = None;
    for (n, expected) in [(2, 0), (1, 1), (4, 0), (3, 1)] {
        s.active = Some(0);
        s.allies[0].runtime.charges = n;
        for _ in 0..n {
            s.play("1501:skill:*").unwrap();
        }
        assert_eq!(s.allies[0].runtime.points, expected);
        s.play("1501:basic:e1").unwrap();
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn natural_show_reprices_remaining_distance_on_speed_change() {
    let l = full();
    let mut j = arena(&l, &["1513", "1002"], 0);
    j.team[0].spd = 160.;
    let mut s = j.open().unwrap();
    let at = s.aha_at.unwrap();
    let av = s.av;
    near(at, GAUGE / (80. + 0.2 * 160.));
    s.allies[0].energy = j.team[0].cap;
    s.play("1513:ult:*").unwrap();
    assert!(s.speed(0) > 160.);
    near(s.av, av);
    near(
        s.aha_at.unwrap() - av,
        (at - av) * 112. / (80. + s.speed(0) * 0.2),
    );
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn fox_awards_do_not_bounce_back_as_energy() {
    let l = full();
    let mut j = arena(&l, &["1505", "8009", "1002"], 0);
    j.team[1].spd = 200.;
    let mut s = j.open().unwrap();
    assert_eq!(s.active, Some(1));
    near(s.allies[0].energy, 240.);
    assert_eq!((s.award_count(0), s.award_count(1)), (20, 20));
    s.play("8009:skill:*").unwrap();
    near(s.allies[0].energy, 250.);
    near(s.allies[0].runtime.bank, 10.);
    assert_eq!((s.award_count(0), s.award_count(1)), (30, 30));
    assert_eq!(s.allies[1].runtime.awards, vec![(20., 1), (10., 2)]);
    s.active = Some(2);
    let av = s.av; // Interrupt another actor, before the natural show.
    s.play("1505:ult:*").unwrap();
    near(s.allies[0].energy, 15.);
    near(s.av, av);
    near(s.allies[0].runtime.bank, 15.);
    assert_eq!(s.award_count(0), 35);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn expired_award_is_recycled_only_once() {
    let l = full();
    for rank in [0, 2] {
        let mut j = arena(&l, &["1505", "1501", "1002"], rank);
        j.team[1].spd = 250.;
        let mut s = j.open().unwrap();
        s.aha_at = None;
        s.allies[0].energy = 0.;
        s.play("1501:basic:e1").unwrap();
        assert_eq!(s.active, Some(1));
        assert_eq!(s.award_count(1), 20);
        s.play("1501:basic:e1").unwrap();
        assert_eq!(s.award_count(1), 0);
        let share = if rank == 0 { 10 } else { 20 };
        near(s.allies[0].energy, share as f64);
        assert_eq!(s.award_count(0), 20 + share);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn fortune_floor_and_paid_repeat() {
    let l = full();
    let mut j = arena(&l, &["1002", "1502", "1105"], 0);
    j.team[0].spd = 200.;
    j.team[0].elation = 0.;
    j.team[1].elation = 0.5;
    for (cmd, hits) in [("1002:basic:e1", 1.), ("1002:skill:e1", 2.)] {
        let mut s = j.open().unwrap();
        let mut none = s.fork();
        none.allies[1].runtime.applause = 0;
        none.allies[1].runtime.awards.clear();
        s.play(cmd).unwrap();
        none.play(cmd).unwrap();
        near(
            s.allies[0].damage - none.allies[0].damage,
            7535.1066 * 0.2 * 1.5 * 0.8 * hits,
        );
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn solo_toast_heat_and_non_consuming_proc() {
    let l = full();
    let mut j = arena(&l, &["1002", "1513", "1105"], 0);
    j.team[0].spd = 200.;
    let mut s = j.open().unwrap();
    s.aha_at = None;
    for n in 1..=5 {
        s.active = Some(0);
        s.play("1002:basic:e1").unwrap();
        assert_eq!(s.punchlines, 1 + 2 * n);
        assert_eq!(s.award_count(1), 20 + 2 * n);
        assert_eq!(s.allies[1].runtime.points, 3 * n);
        near(s.allies[0].fx.get(Fx::Midsummer), 0.48);
        assert_eq!(s.allies[1].runtime.charges, usize::from(n >= 4));
        assert_eq!(s.allies[1].damage > 0., n >= 4);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn galaxy_only_self_single_target_and_three_new_basics() {
    let l = full();
    for (id, target, eligible) in [
        ("1506", "*", true),
        ("1501", "*", false),
        ("1502", "*", false),
        ("1503", "1002", false),
        ("8009", "1002", false),
        ("8009", "8009", true),
    ] {
        let mut j = arena(&l, &[id, "1002"], 0);
        j.team[0].spd = 200.;
        let mut control = j.clone();
        for job in [&mut j, &mut control] {
            job.team[0].card = 23057;
            job.team[0].cp = vec![0.18, 0.2, 20., 3.];
        }
        control.team[0].cp[2] = 0.;
        let mut a = j.open().unwrap();
        let mut b = control.open().unwrap();
        for s in [&mut a, &mut b] {
            s.active = Some(1);
            s.allies[0].energy = j.team[0].cap;
            s.play(&format!("{id}:ult:{target}")).unwrap();
        }
        assert_eq!(
            a.punchlines,
            b.punchlines + 20 * usize::from(eligible),
            "{id} -> {target}"
        );
    }
    let mut j = arena(&l, &["8009", "1002"], 0);
    j.team[0].card = 23057;
    j.team[0].cp = vec![0.3, 0.36, 40., 3.];
    let mut s = j.open().unwrap();
    s.allies[1].energy = j.team[1].cap;
    for (target, n, bonus) in [
        ("1002", 0, 0),
        ("8009", 0, 40),
        ("8009", 2, 0),
        ("1002", 1, 0),
        ("8009", 0, 40),
    ] {
        for _ in 0..n {
            s.active = Some(0);
            s.play("8009:basic:e1").unwrap();
        }
        s.active = Some(1);
        s.allies[0].energy = j.team[0].cap;
        let before = s.punchlines;
        s.play(&format!("8009:ult:{target}")).unwrap();
        assert_eq!(s.punchlines - before, 5 + bonus);
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_resource_bias_uses_live_sp_and_score() {
    let mut j = arena(&full(), &["1506", "1501"], 0);
    j.team[1].spd = 180.;
    j.team[1].params[1][1] = 0.;
    let mut start = j.open().unwrap();
    start.allies[0].energy = 60.;
    start.play("1506:ult:*").unwrap();
    let sample = |sp, score| {
        let mut counts = [0; 3];
        for seed in 0..256 {
            let mut s = start.fork();
            s.rng = seed;
            s.sp = sp;
            s.allies[0].energy = score;
            let jokes = s.punchlines;
            s.play("1501:skill:*").unwrap();
            let reward = match (s.sp > sp - 1, s.punchlines - jokes) {
                (true, 1) => 1,
                (false, 4) => 2,
                (false, 1) => 0,
                x => panic!("{x:?}"),
            };
            counts[reward] += 1;
            near(s.allies[0].runtime.loot_chance, 0.2);
        }
        assert!(counts.iter().all(|&n| n > 0));
        counts
    };
    let high = sample(5, 240.);
    let low_sp = sample(1, 240.);
    let low_score = sample(5, 60.);
    assert!(
        low_sp[1] > high[1] && low_score[2] > high[2],
        "{low_sp:?} {high:?} {low_score:?}"
    );
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn silver_paid_box_moves_to_incoming_enemies_once() {
    let mut j = arena(&full(), &["1506", "1002", "1105"], 0);
    j.team[1].spd = 200.;
    j.waves[0].group.truncate(1);
    j.waves[0].field = 1;
    j.waves[1] = j.waves[0].clone();
    j.waves[0].group[0].bars = vec![1.];
    j.waves[0].hp = 1.;
    let mut s = j.open().unwrap();
    s.allies[0].energy = 60.;
    s.play("1506:ult:*").unwrap();
    s.allies[2].energy = j.team[2].cap;
    let mut copy = s.fork();
    for branch in [&mut s, &mut copy] {
        branch.play("1002:skill:e1").unwrap();
        assert_eq!(branch.wave, 1);
        near(branch.allies[0].runtime.loot_chance, 0.2);
        assert!(branch.allies[0].damage > 0.);
        near(branch.enemies[0].hp, 1e10 - branch.allies[0].damage);
    }
    assert_eq!((s.rng, s.damage, s.sp), (copy.rng, copy.damage, copy.sp));
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn lucky_targets_and_wave_energy_are_distinct() {
    let l = full();
    for (id, target, refresh) in [
        ("1501", "*", false),
        ("1502", "*", true),
        ("1503", "1002", true),
        ("1506", "*", true),
        ("8009", "8009", true),
    ] {
        let mut j = arena(&l, &[id, "1002", "1105"], 0);
        j.team[0].card = 23054;
        j.team[0].cp = vec![0.18, 0.1, 0.3, 3., 0.12, 15.];
        j.team[1].spd = 200.;
        j.waves[0].group.truncate(1);
        j.waves[0].field = 1;
        j.waves[1] = j.waves[0].clone();
        j.waves[0].group[0].bars = vec![1.];
        j.waves[0].hp = 1.;
        let mut s = j.open().unwrap();
        assert_eq!(s.allies[0].fx.find(Fx::Lucky).unwrap().turns, 3);
        s.allies[2].energy = j.team[2].cap;
        s.allies[0].energy = 0.;
        s.play("1002:basic:e1").unwrap();
        assert_eq!(s.wave, 1);
        near(s.allies[0].energy, if id == "1506" { 0. } else { 15. });
        s.active = Some(1);
        s.allies[0].fx.items.retain(|e| e.key != Fx::Lucky);
        s.allies[0].energy = j.team[0].cap;
        s.play(&format!("{id}:ult:{target}")).unwrap();
        assert_eq!(
            s.allies[0].fx.find(Fx::Lucky).map(|e| e.turns),
            refresh.then_some(3),
            "{id}"
        );
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn lucky_aura_does_not_stack_and_falls_back_on_expiry() {
    let mut j = arena(&full(), &["1502", "1503", "1002"], 0);
    j.team[2].spd = 200.;
    let base = j.open().unwrap();
    let (crit, cd) = (base.crit(2), base.crit_damage(2));
    j.team[0].card = 23054;
    j.team[0].cp = vec![0.18, 0.1, 0.3, 3., 0.12, 15.];
    j.team[1].card = 23054;
    j.team[1].cp = vec![0.3, 0.14, 0.6, 3., 0.2, 15.];
    let mut s = j.open().unwrap();
    for (owner, rate, damage) in [(1, 0.14, 0.6), (0, 0.1, 0.3)] {
        near(s.crit(2) - crit, rate);
        near(s.crit_damage(2) - cd, damage);
        s.allies[owner].fx.items.retain(|e| e.key != Fx::Lucky);
    }
    near(s.crit(2), crit);
    near(s.crit_damage(2), cd);
}
