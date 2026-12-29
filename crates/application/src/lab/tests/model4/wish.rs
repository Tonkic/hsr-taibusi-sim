use super::*;

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn wish_cannot_choose_self_or_a_fallen_ally() {
    let l = full();
    let j = arena(&l, &["1511", "1001", "1002"], 0);
    let mut s = j.open().unwrap();
    s.active = Some(0);
    s.allies[1].hp = 0.;
    let skills = s
        .choices()
        .into_iter()
        .filter(|c| c.action == Action::Skill)
        .map(|c| c.text(&j))
        .collect::<Vec<_>>();
    assert_eq!(skills, ["1511:skill:1002"]);
    assert!(s.play("1511:skill:1511").is_err());
    assert!(s.play("1511:skill:1001").is_err());
    assert!(s.line.is_empty());
    s.allies[2].hp = 0.;
    assert!(!s.choices().iter().any(|c| c.action == Action::Skill));
    assert!(s.choices().iter().any(|c| c.action == Action::Basic));
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn wish_support_credit_reopens_only_after_own_ultimate() {
    let l = full();
    let mut j = arena(&l, &["1511", "1001", "1222"], 0);
    j.team[0].spd = 300.;
    let mut s = j.open().unwrap();
    s.aha_at = None;
    s.allies[0].energy = 0.;
    s.allies[1].energy = j.team[1].cap;
    for (actor, cmd) in [
        (1, "1001:skill:1511"),
        (1, "1001:skill:1511"),
        (2, "1222:skill:*"),
    ] {
        s.active = Some(actor);
        s.allies[0].hp -= 100.;
        s.play(cmd).unwrap();
        assert_eq!(s.allies[0].energy, 1.);
    }
    s.active = Some(1);
    s.allies[0].energy = 8.;
    s.play("1511:ult:*").unwrap();
    assert_eq!(s.allies[0].energy, 0.);
    s.sp = 1;
    s.play("1001:skill:1511").unwrap();
    assert_eq!(s.allies[0].energy, 1.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn debt_tracks_actual_loss_without_crediting_damage_twice() {
    let l = full();
    let mut j = arena(&l, &["1511", "1002"], 0);
    j.team[0].spd = 300.;
    let mut s = j.open().unwrap();
    s.aha_at = None;
    s.allies[1].energy = j.team[1].cap;
    s.play("1511:basic:e1").unwrap();
    assert!(s.damage > 0.);
    assert_eq!(s.damage, s.allies[0].damage);
    assert_eq!(s.enemies[0].elation_debt, s.damage * 0.25);
    assert_eq!(s.enemies[0].hp, 1e10 - s.damage);
    assert_eq!(s.enemies[1].elation_debt, 0.);
    assert_eq!(s.debt_loss, 0.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn debt_carry_is_capped_per_bar_and_reset_for_new_enemies() {
    let l = full();
    for (rank, hp, occupied) in [(0, 100., 0.), (6, 80., 20.)] {
        for (next, carry) in [
            (200., if rank == 6 { 40. } else { 20. }),
            (800., if rank == 6 { 160. } else { 25. }),
        ] {
            let mut j = arena(&l, &["1511", "1002"], rank);
            j.team[0].spd = 300.;
            let w = &mut j.waves[0];
            w.group.truncate(1);
            w.field = 1;
            w.group[0].bars = vec![100., next];
            w.hp = 100. + next;
            let mut later = w.clone();
            later.group[0].bars = vec![100.];
            later.hp = 100.;
            j.waves.truncate(1);
            j.waves.push(later);
            let mut s = j.open().unwrap();
            s.aha_at = None;
            s.allies[1].energy = j.team[1].cap;
            assert_eq!(s.enemies[0].hp, hp);
            assert_eq!(s.debt_loss, occupied);
            assert_eq!(s.damage, 0.);
            let mut fork = s.fork();
            for a in [&mut s, &mut fork] {
                a.play("1511:basic:e1").unwrap();
                assert_eq!(a.enemies[0].phase, 1);
                assert_eq!(a.enemies[0].elation_debt, carry);
                assert_eq!(a.enemies[0].hp, next - carry);
                assert_eq!(a.debt_loss, occupied + carry);
                assert_eq!(a.damage, hp);
                a.active = Some(0);
                a.play("1511:basic:e1").unwrap();
                assert_eq!(a.enemies[0].serial, 2);
                assert_eq!(a.enemies[0].hp, hp);
                assert_eq!(a.enemies[0].elation_debt, occupied);
                assert_eq!(a.damage + a.debt_loss, 100. + next + occupied);
            }
        }
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn wish_six_advances_the_show_only_once() {
    let l = full();
    for rank in [5, 6] {
        let mut j = arena(&l, &["1511", "1002"], rank);
        j.team[0].spd = 300.;
        let mut s = j.open().unwrap();
        s.active = Some(1);
        s.allies[0].dist = 7777.;
        let pool = s.punchlines;
        for n in 0..2 {
            s.allies[0].energy = 8.;
            s.aha_at = Some(s.av + 100.);
            s.play("1511:ult:*").unwrap();
            assert_eq!(s.allies[0].dist, 7777.);
            assert_eq!(s.aha_at == Some(s.av), rank == 6 && n == 0);
            assert_eq!(s.punchlines, pool + if rank == 6 { 100 } else { 0 });
        }
    }
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn nested_emissary_break_is_one_dream_not_two() {
    let l = full();
    let mut j = arena(&l, &["1511", "1308", "1002"], 0);
    j.team[0].spd = 300.;
    for m in &mut j.waves[0].group {
        m.elements = vec![j.team[0].element];
        m.tough = 10.;
    }
    let mut s = j.open().unwrap();
    s.aha_at = None;
    s.allies[2].energy = j.team[2].cap;
    let sp = s.sp;
    s.play("1511:skill:1002").unwrap();
    assert_eq!(s.sp, sp);
    assert!(s.allies[2].damage > 0.);
    assert!(s.breaks > 1);
    assert_eq!(s.allies[1].energy, 6.);
    assert_eq!(s.allies[0].energy, 1.);
}

#[test]
#[ignore = "frozen STAR_TEST_DATA"]
fn finale_does_not_multiply_other_true_damage() {
    let l = full();
    let mut j = arena(&l, &["1511", "1415", "8009"], 0);
    j.team[0].spd = 300.;
    let mut results = vec![];
    for ratio in [0., 0.24] {
        j.team[1].params[1][0] = ratio;
        let mut s = j.open().unwrap();
        s.aha_at = None;
        s.active = Some(1);
        s.allies[2].energy = j.team[2].cap;
        s.play("1415:skill:*").unwrap();
        assert_eq!(s.allies[0].fx.get(Fx::Vigil), ratio);
        let before = s.damage;
        s.active = Some(0);
        s.play("8009:ult:1511").unwrap();
        results.push(s.damage - before);
    }
    assert!(results[0] > 0.);
    assert!(
        (results[1] / results[0] - 1.44 / 1.20).abs() < 1e-8,
        "{results:?}"
    );
}
