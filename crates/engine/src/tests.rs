use super::*;
fn unit(id: &str) -> Unit {
    Unit {
        id: id.into(),
        path: star_domain::Path::Shaman,
        initial_sp: 0,
        resistance: 0.,
        all_damage: 0.,
        kit: Kit::Energy,
        element: Element::Wind,
        shapes: [Shape::Enemy, Shape::Ally, Shape::Ally],
        params: [
            vec![1.],
            vec![0.4, 0.5, 3., 0.25],
            vec![50., 2., 0.5],
            vec![0.2],
        ],
        trace: [vec![0.2], vec![0.], vec![0.]],
        rank: 0,
        resource: None,
        enhanced: vec![],
        four: 0,
        sets: vec![],
        card: 0,
        cp: vec![],
        hp: 100.,
        atk: 100.,
        base_atk: 80.,
        base_hp: 100.,
        spd: 120.,
        base_spd: 100.,
        station: 0.1,
        crit: 0.,
        cd: 1.,
        cap: 100.,
        regen: 1.,
        start: 0.,
        turn: 0.,
        bonus: 0.,
        basic_bonus: 0.,
        passive: 0.,
        taunt: 100.,
        opening: 0.,
        crit_turns: 0.,
        heal: 0.,
        hit: 1.,
        elation: 0.,
        be: 0.,
        thunder: 0.,
        skill: 0.,
        ult: 0.,
        follow: 0.,
        debuff: 0.,
        armor: 0.,
        base_def: 0.,
        warrior: false,
        healer: false,
        support: true,
    }
}
fn spec() -> Job {
    let m = Monster {
        script: EnemyScript::Basic,
        id: 1,
        name: "dummy".into(),
        level: 80,
        bars: vec![300.],
        speed: 120.,
        tough: 30.,
        armor: 0.,
        elements: vec![Element::Wind],
        attack: 10.,
        resist: 0.,
        elite: false,
        proxy: false,
    };
    Job {
        model: 2,
        team: vec![unit("a"), unit("b")],
        waves: vec![Wave {
            field: 1,
            hp: 300.,
            leader: None,
            conquest: None,
            reinforcement: None,
            group: vec![m],
        }],
        side: 0,
        seed: 12352,
        sp: 3,
        rounds: 30,
        maze: true,
        boss: false,
        single: false,
        zero: false,
        clear: true,
        turbulence: 0.,
        stack_field: false,
        boss_field: false,
        field: 0,
        bonus: vec![],
        story_event: false,
    }
}
#[test]
fn ties_rng_and_branch_isolation() {
    let j = spec();
    let mut s = j.open().unwrap();
    assert_eq!((s.active, s.rng, s.sp), (Some(0), 12352, 3));
    assert_eq!(s.atk(0), 108.);
    for _ in 0..2 {
        let mut next = s.fork();
        next.play("a:basic:e1").unwrap();
        assert_eq!(
            (next.active, next.av, next.rng, next.sp),
            (Some(1), s.av, 99280543, 4)
        );
        assert_eq!(
            (next.enemies[0].tough, next.allies[0].energy, next.damage),
            (20., 70., 97.2)
        );
        next.play("b:basic:e1").unwrap();
        assert_eq!(next.allies.iter().map(|a| a.hp).sum::<f64>(), 190.);
    }
    for cmd in ["wait", "b:basic:e1", "a:basic:e2"] {
        assert_eq!(s.play(cmd), Err(Failure::Illegal));
    }
    assert_eq!(
        (s.enemies[0].tough, s.allies[0].energy, s.damage, s.rng),
        (30., 50., 0., 12352)
    );
}
#[test]
fn boundary_and_ultimate_priority() {
    let mut j = spec();
    j.zero = true;
    j.waves[0].group[0].speed = 0.;
    for u in &mut j.team {
        u.spd = GAUGE / 150.;
    }
    let s = j.open().unwrap();
    assert_eq!(s.end, End::Timeout);
    assert!(s.choices().is_empty());
    j.team[0].spd = 120.;
    j.team[0].start = 30.;
    let mut s = j.open().unwrap();
    s.play("a:basic:e1").unwrap();
    assert_eq!(s.active, None);
    assert!(s.ready(0));
    assert_eq!(s.choices().last().unwrap().action, Action::Wait);
    s.play("a:ult:b").unwrap();
    assert!(s.ready(1));
    s.play("wait").unwrap();
    assert_eq!(s.end, End::Timeout);
}
#[test]
fn break_death_phase_and_serial() {
    let mut j = spec();
    let w = &mut j.waves[0];
    w.group[0].bars = vec![300., 10.];
    w.group[0].tough = 10.;
    w.hp = 310.;
    let second = w.clone();
    j.waves.push(second);
    let mut s = j.open().unwrap();
    s.play("a:basic:e1").unwrap();
    assert_eq!((s.enemies[0].phase, s.breaks, s.kills), (1, 1, 0));
    assert!(s.enemies[0].fx.items.is_empty());
    s.play("b:basic:e1").unwrap();
    assert_eq!((s.wave, s.kills, s.enemies[0].serial), (1, 1, 2));
    assert_eq!(s.damage, 310.);
    assert_eq!(s.play("a:basic:e1"), Err(Failure::Illegal));
}
#[test]
fn refreshing_same_value_resets_clock() {
    let j = spec();
    let mut s = j.open().unwrap();
    let t = Subject::Ally(0);
    s.apply(t, Fx::Atk, 1., 2., 1, Cause::Talent);
    s.allies[0].fx.begin();
    s.apply(t, Fx::Atk, 1., 2., 1, Cause::Talent);
    s.tick(t);
    assert_eq!(s.fx(t).find(Fx::Atk).unwrap().turns, 2);
    s.allies[0].fx.begin();
    s.tick(t);
    s.tick(t);
    assert_eq!(s.fx(t).get(Fx::Atk), 1.);
    s.allies[0].fx.begin();
    s.tick(t);
    assert!(!s.fx(t).any());
}

#[test]
fn bounded_search_keeps_verified_prefix_and_honors_cancel() {
    let j = spec();
    let mut s = j.open().unwrap();
    s.play("a:basic:e1").unwrap();
    assert!(matches!(
        s.solve(33, 1, &|| false),
        Err(SearchError::Budget)
    ));
    assert!(matches!(
        s.solve(3, 24001, &|| false),
        Err(SearchError::Budget)
    ));
    assert!(matches!(
        s.solve(3, 1800, &|| true),
        Err(SearchError::Cancelled)
    ));
    let chosen = s.solve(3, 1800, &|| false).unwrap();
    assert!(chosen.state.line.starts_with(&s.line));
    assert!(chosen.expanded <= 1800 && chosen.trials <= 8);
    assert_eq!(s.line.len(), 1);
    assert_eq!(s.end, End::Playing);
    let mut replay = j.open().unwrap();
    for c in &chosen.state.line {
        replay.play(&c.text(&j)).unwrap();
    }
    assert_eq!(quality(&chosen.state), quality(&replay));
    assert_eq!(replay.rng, chosen.state.rng);
}

fn strife_job() -> Job {
    let mut j = spec();
    j.model = 4;
    j.team.extend([unit("c"), unit("d")]);
    let w = &mut j.waves[0];
    w.hp = 20000.;
    w.group[0].bars = vec![10000., 10000.];
    w.conquest = Some(Box::new(Monster {
        id: 2,
        speed: 0.,
        bars: vec![1000.],
        ..w.group[0].clone()
    }));
    j
}

#[test]
fn strife_armor_is_per_attack_and_never_player_damage() {
    let j = strife_job();
    let mut s = j.open().unwrap();
    let start = s.enemies[0].dist;
    let energy = s.allies[0].energy;
    for _ in 0..6 {
        s.armor_attack(0, 1);
    }
    assert_eq!(s.strife.as_ref().unwrap().layers, 1);
    assert_eq!(s.recoil, 0.);
    s.armor_attack(0, 1);
    assert_eq!(s.enemies[0].dist, start + 1000.);
    assert_eq!(s.allies[0].energy, energy + 15.);
    assert_eq!(s.recoil, 1000.);
    s.armor_attack(0, 1);
    assert_eq!(s.recoil, 1100.);
    assert_eq!(s.enemies[0].hp, 8900.);
    assert_eq!(s.damage, 0.);
    assert!((s.progress() - 0.055).abs() < 1e-10);
}

#[test]
fn strife_liberation_is_once_and_summons_are_not_objectives() {
    let j = strife_job();
    let mut s = j.open().unwrap();
    s.lance_turn();
    assert_eq!(s.enemies.len(), 5);
    assert_eq!(s.enemies[2].serial, 1);
    assert_eq!(s.progress(), 0.);
    assert_eq!(s.recovery_cap(0), 50.);
    s.deal(0, 500., Some(0));
    assert_eq!(s.recovery_cap(0), 75.);
    assert_eq!(s.progress(), 0.);
    let mut fork = s.fork();
    for state in [&mut s, &mut fork] {
        state.deal(0, 10000., Some(0));
        state.settle();
        state.settle();
        assert_eq!(state.historical(2).id, 2);
        assert_eq!(state.recovery_cap(0), 100.);
        assert_eq!(state.summon_damage, 1000.);
        assert_eq!(state.recoil, 1350.);
        assert_eq!(state.enemies[1].hp, 8650.);
        assert_eq!(state.kills, 1);
        let at = state.strife.as_ref().unwrap().lance_at;
        state.deal(1, 10000., Some(1));
        state.settle();
        assert_eq!(state.enemies.len(), 1);
        assert_eq!(state.strife.as_ref().unwrap().lance_at, at);
        state.av = at;
        state.lance_turn();
        assert_eq!(state.enemies.len(), 5);
        assert_eq!(state.enemies[2].phase, 1);
        assert_eq!(state.enemies[2].serial, 1);
        assert_eq!(state.enemies[0].serial, 6);
        assert_eq!(state.progress(), 0.5);
        state.av = state.strife.as_ref().unwrap().lance_at;
        for i in 0..4 {
            state.apply(Subject::Ally(i), Fx::Barrier, 60., 2., 0, Cause::Talent);
        }
        state.lance_turn();
        assert_eq!(state.enemies.len(), 1);
        assert!(!state.toughness_locked(0));
        assert_eq!(state.recovery_cap(0), 85.);
        assert!(state.allies.iter().all(|a| a.hp == 20.));
        assert_eq!(state.kills, 1);
        assert_eq!(state.recoil, 1350.);
        state.deal(0, 10000., Some(1));
        state.settle();
        assert_eq!(state.end, End::Win);
        assert_eq!(state.damage - state.summon_damage + state.recoil, 20000.);
    }
}

#[test]
fn strife_titan_glory_and_phase_clear() {
    let j = strife_job();
    let mut s = j.open().unwrap();
    assert!(s.strife_turn(0));
    assert_eq!(s.allies.iter().filter(|a| a.hp == 84.).count(), 3);
    assert_eq!(s.allies.iter().filter(|a| a.hp == 58.).count(), 1);
    assert!(s.strife_turn(0));
    assert_eq!(s.strife.as_ref().unwrap().layers, 12);
    assert_eq!(s.plating_factor(0), 0.7);
    let c = s
        .choices()
        .into_iter()
        .find(|c| c.action == Action::Skill)
        .unwrap();
    s.glory_action(c);
    s.glory_action(c);
    assert_eq!(s.strife.as_ref().unwrap().glory, [2, 1, 1, 1]);
    for _ in 0..6 {
        s.armor_attack(0, 1);
    }
    assert_eq!(s.strife.as_ref().unwrap().layers, 0);
    assert_eq!(s.recoil, 1000.);
    s.deal(0, 1e6, None);
    s.settle();
    assert_eq!(s.strife.as_ref().unwrap().glory, [0; 4]);
    assert_eq!(s.enemies.len(), 1);
    s.deal(0, 1e6, None);
    s.settle();
    assert!(s.enemies.is_empty());
    assert_eq!(s.kills, 1);
    assert_eq!(s.recoil, 1000.);
    assert_eq!(s.end, End::Win);
}

#[test]
fn foe_bounce_credits_each_shield_and_rear_recipient_once() {
    let mut j = strife_job();
    j.team[1].kit = Kit::Rules(Rule::Wager);
    j.team[1].params[1] = vec![0., 100., 3., 2.];
    j.team[1].params[3] = vec![0., 7., 0.1];
    j.team[1].trace[0] = vec![0.02, 0.48, 1600.];
    j.team[3].kit = Kit::Rules(Rule::Magma);
    j.team[3].params[3] = vec![0., 2., 8., 0.];
    let mut s = j.open().unwrap();
    let old = s.allies[3].runtime.points;
    let mut fork = s.fork();
    for a in [&mut s, &mut fork] {
        a.hostile_hits(0, &[(0, 1.), (1, 1.), (2, 1.), (3, 1.), (3, 1.)], 5., false);
        assert!(a.allies.iter().all(|x| x.hp == 100.));
        assert_eq!(a.allies[3].energy, 60.);
        assert_eq!(a.allies[3].runtime.points, old + 1);
        assert_eq!(a.allies[1].runtime.points, 5);
        a.counter(0, 0, true, 0.);
        assert_eq!(a.allies[1].runtime.points, 6);
        assert_eq!(a.allies[3].runtime.points, old + 1);
    }
}

#[test]
fn vanguard_and_reinforcements_have_separate_health_ledgers() {
    let mut j = spec();
    j.model = 4;
    let w = &mut j.waves[0];
    w.group[0].script = EnemyScript::Vanguard;
    w.reinforcement = Some(Box::new(Monster {
        script: EnemyScript::Fighter,
        id: 2,
        bars: vec![100.],
        ..w.group[0].clone()
    }));
    let mut s = j.open().unwrap();
    assert_eq!(s.plating_factor(0), 0.8);
    for _ in 0..5 {
        s.armor_attack(0, 1);
    }
    assert_eq!(s.recoil, 0.);
    s.armor_attack(0, 1);
    assert_eq!(s.recoil, 45.);
    assert_eq!(s.allies[0].energy, 65.);
    s.armor_attack(0, 1);
    assert_eq!(s.recoil, 54.);
    assert!(s.scripted_turn(0));
    assert_eq!(s.enemies[0].plating, 6);
    assert_eq!(s.enemies.len(), 3);
    assert_eq!(s.enemies[1].owner_serial, Some(1));
    let progress = s.progress();
    for _ in 0..4 {
        s.armor_attack(1, 2);
    }
    assert_eq!(s.summon_recoil, 16.);
    s.deal(1, 70., Some(0));
    assert_eq!(s.progress(), progress);
    s.deal(0, 300., Some(0));
    s.settle();
    assert_eq!(s.end, End::Win);
    assert_eq!(s.kills, 1);
    assert_eq!(s.historical(3).id, 2);
    assert_eq!(s.damage - s.summon_damage + s.recoil, 300.);
}

#[test]
fn devourer_releases_on_sixth_attack_break_or_kill() {
    let mut j = spec();
    j.model = 4;
    j.waves[0].group[0].script = EnemyScript::Devourer;
    let mut s = j.open().unwrap();
    s.scripted_turn(0);
    let victim = s.enemies[0].feast.unwrap().target;
    let other = 1 - victim;
    assert_eq!(s.recovery_cap(victim), 50.);
    assert_eq!(s.atk(victim), 28.);
    for end in 0..3 {
        let mut a = s.fork();
        a.armor_attack(other, 0);
        assert_eq!(a.enemies[0].feast.unwrap().stacks, 6);
        match end {
            0 => {
                for _ in 0..5 {
                    a.armor_attack(other, 1);
                }
                assert_eq!(a.enemies[0].feast.unwrap().stacks, 1);
                assert!((a.atk(victim) - (108. - 80. / 6.)).abs() < 1e-8);
            }
            1 => a.enemies[0].tough = 0.,
            _ => {
                a.deal(0, 300., Some(other));
            }
        }
        a.armor_attack(other, 1);
        assert!(a.enemies[0].feast.is_none());
        assert_eq!(a.recovery_cap(victim), 100.);
        assert_eq!(a.atk(victim), 108.);
        assert_eq!(a.atk(other), 148.);
        for _ in 0..3 {
            a.allies[other].fx.begin();
            a.tick(Subject::Ally(other));
        }
        assert_eq!(a.atk(other), 108.);
    }
}

#[test]
fn turn_damage_is_attributed_once_without_consuming_armor() {
    let mut j = spec();
    j.model = 4;
    j.waves[0].group[0].script = EnemyScript::Fighter;
    let mut s = j.open().unwrap();
    s.apply(Subject::Enemy(0), Fx::Dot, 10., 1., 0, Cause::Break);
    s.apply(Subject::Enemy(0), Fx::Frozen, 20., 1., 1, Cause::Talent);
    s.active = None;
    for a in &mut s.allies {
        a.dist = GAUGE;
    }
    s.enemies[0].dist = 0.;
    s.resume();
    assert_eq!(s.allies[0].damage, 7.);
    assert_eq!(s.allies[1].damage, 14.);
    assert_eq!(s.damage, 21.);
    assert_eq!(s.enemies[0].plating, 3);
    assert_eq!(s.recoil, 0.);
}

fn encounter_job(script: EnemyScript) -> Job {
    let mut j = spec();
    j.model = 4;
    j.team.extend([unit("c"), unit("d")]);
    for u in &mut j.team {
        u.hp = 2000.;
        u.crit = 1.;
    }
    let w = &mut j.waves[0];
    let m = &mut w.group[0];
    m.script = script;
    m.bars = vec![10000.];
    w.hp = 10000.;
    w.reinforcement = script.summons().map(|kind| {
        Box::new(Monster {
            script: kind,
            bars: vec![1000.],
            id: 2,
            speed: if kind == EnemyScript::Archer {
                0.
            } else {
                100.
            },
            ..m.clone()
        })
    });
    j
}

#[test]
fn reject_mismatched_or_out_of_scope_summons() {
    let j = encounter_job(EnemyScript::Swarm);
    for n in 0..6 {
        let mut q = j.clone();
        match n {
            0 => q.single = true,
            1 => q.model = 3,
            2 => q.maze = false,
            3 => q.waves[0].reinforcement = None,
            4 => q.waves[0].reinforcement.as_mut().unwrap().script = EnemyScript::Archer,
            _ => q.waves[0].reinforcement.as_mut().unwrap().speed = 0.,
        }
        assert!(matches!(q.open(), Err(Failure::Unsupported)));
    }
}

#[test]
fn rehearsal_starts_at_quarter_gauge_and_interrupt_pays_once() {
    let j = encounter_job(EnemyScript::Rocker);
    let mut s = j.open().unwrap();
    assert_eq!(s.enemies[0].moves, 1);
    assert!((s.enemies[0].dist - 2500.).abs() < 1e-8);
    assert!(s.enemies[0].invasion.rehearsal);
    assert_eq!(s.allies[0].hp, 2000.);
    assert_eq!(s.allies[3].hp, 1972.);
    let mut missed = s.fork();
    missed.scripted_turn(0);
    assert_eq!(missed.allies[3].hp, 1922.);
    s.interrupt_rehearsal();
    s.interrupt_rehearsal();
    assert_eq!(s.punchlines, 10);
    assert_eq!(s.invasion_vulnerability(0), 0.4);
    s.scripted_turn(0);
    assert_eq!(s.allies[3].hp, 1972.);
    assert_eq!(s.allies[0].hp, 1972.);
    assert_eq!(s.punchlines, 20);
}

#[test]
fn griffin_links_only_live_archers_and_dismisses_without_extra_kills() {
    let j = encounter_job(EnemyScript::Griffin);
    let mut s = j.open().unwrap();
    s.scripted_turn(0);
    assert_eq!(s.enemies.len(), 3);
    assert_eq!(s.enemy_speed(1), 0.);
    assert_eq!(s.enemies[1].owner_serial, Some(1));
    assert_eq!(s.allies[0].hp, 1970.);
    s.enemies[1].tough = 0.;
    s.scripted_turn(0);
    assert_eq!(s.allies[0].hp, 1915.);
    assert_eq!(s.enemies[1].tough, 30.);
    assert!(s.enemies[0].invasion.charging);
    s.deal(1, 1100., Some(0));
    s.settle();
    s.settle();
    assert_eq!((s.summon_damage, s.recoil, s.kills), (1000., 1200., 1));
    s.deal(0, 10000., Some(0));
    s.settle();
    assert_eq!(s.end, End::Win);
    assert_eq!(s.kills, 2);
    assert_eq!(s.damage - s.summon_damage + s.recoil, 10000.);
    assert_eq!(s.historical(3).id, 2);
}

#[test]
fn rival_is_a_decision_and_only_larvae_block_non_rival_crits() {
    let mut j = encounter_job(EnemyScript::Swarm);
    j.waves[0].group[0].speed = 200.;
    let mut s = j.open().unwrap();
    assert_eq!(s.av, 50.);
    assert_eq!(s.enemies.len(), 5);
    assert_eq!(s.choices().len(), 4);
    assert!(s.choices().iter().all(|c| c.action == Action::Rival));
    assert!(s.play("wait").is_err());
    assert!(s.play("rival:x").is_err());
    let mut other = s.fork();
    other.play("rival:a").unwrap();
    s.play("rival:c").unwrap();
    assert_eq!(
        (s.active, s.av, s.sp, s.allies[2].turns),
        (Some(2), 50., 3, 0)
    );
    assert_eq!(other.active, Some(0));
    assert_eq!(s.enemy_speed(0), 300.);
    assert_eq!(s.break_bonus(2), 2.);
    assert_eq!(s.break_bonus(0), 0.);
    assert!(!s.strike(0, 1, 1., 0., Action::Basic));
    assert!(s.strike(2, 1, 1., 0., Action::Basic));
    assert_eq!(s.progress(), 0.);
    assert!(s.strike(0, 0, 1., 0., Action::Basic));
    assert!(s.play("rival:b").is_err());
}

#[test]
fn chain_explosions_are_once_per_instance_and_collapse_once() {
    let j = encounter_job(EnemyScript::Swarm);
    let mut s = j.open().unwrap();
    s.scripted_turn(0);
    s.choose_rival(0);
    s.deal(1, 900., Some(0));
    for k in 2..5 {
        s.deal(k, 1000., Some(0));
    }
    s.settle();
    s.settle();
    assert_eq!((s.kills, s.enemies.len()), (4, 1));
    assert_eq!(
        (s.recoil, s.summon_recoil, s.damage, s.summon_damage),
        (600., 100., 3900., 3900.)
    );
    assert_eq!(s.invasion_vulnerability(0), 0.9);
    assert_eq!(s.enemies[0].dist, 30000.);
    assert_eq!(s.enemies[0].tough, 0.);
    assert_eq!(s.break_bonus(0), 0.);
    assert!(!s.choosing_rival());
    assert_eq!(s.enemies[0].invasion.regen, 0.);
}

#[test]
fn swarm_regen_obeys_missing_health_and_debt_ceiling() {
    let j = encounter_job(EnemyScript::Swarm);
    let mut s = j.open().unwrap();
    s.scripted_turn(0);
    s.choose_rival(0);
    s.deal(0, 2000., Some(0));
    assert_eq!(s.enemies[0].invasion.regen, 200.);
    for k in 1..5 {
        s.scripted_turn(k);
    }
    assert_eq!(s.enemies[0].dist, 0.);
    assert_eq!(s.enemies[0].invasion.instinct, 5);
    let mut t = s.fork();
    t.enemies[0].elation_debt = 1950.;
    t.scripted_turn(0);
    assert_eq!((t.enemy_heal, t.enemies[0].hp), (50., 8050.));
    s.scripted_turn(0);
    assert_eq!(
        (s.enemy_heal, s.enemies[0].hp, s.damage),
        (200., 8200., 2000.)
    );
    assert_eq!(s.enemies[0].invasion.instinct, 0);
    assert_eq!(s.enemies[0].invasion.regen, 0.);
}

#[test]
fn erosion_counts_hp_not_shields_and_renews_once() {
    let j = encounter_job(EnemyScript::Griffin);
    let mut s = j.open().unwrap();
    s.apply(
        Subject::Ally(1),
        Fx::Barrier,
        100.,
        2.,
        0,
        Cause::Action(Action::Skill),
    );
    s.scripted_turn(0);
    assert_eq!(s.allies[1].erosion, 0.);
    assert_eq!(s.allies[0].erosion, 15.);
    s.erosion_attack(0, 0b111);
    assert_eq!(s.allies[0].hp, 1979.);
    assert!((s.allies[0].erosion - 6.).abs() < 1e-8);
    s.heal(1, 0, 10., None);
    assert_eq!(s.allies[0].erosion, 0.);
    assert!(s.allies[0].renewed);
    let mut control = s.fork();
    control.erosion_attack(0, 1);
    assert!(!control.allies[0].renewed);
    for q in [&mut s, &mut control] {
        q.strike(0, 0, 1., 0., Action::Basic);
    }
    assert!((s.damage - control.damage * 1.5).abs() < 1e-8);
    s.erode(1, 99.);
    assert_eq!(s.allies[1].erosion, 0.);
    s.enemies[0].invasion.charging = true;
    s.hostile_all(0, 4.5, 10., false);
    assert_eq!(s.allies[0].hp, 1921.5);
    assert_eq!(s.allies[0].erosion, 0.);
}

#[test]
fn split_uses_an_open_slot_and_wind_survives_the_source() {
    let j = encounter_job(EnemyScript::Swarm);
    let mut s = j.open().unwrap();
    s.scripted_turn(0);
    s.choose_rival(0);
    s.deal(4, 1000., Some(1));
    s.settle();
    s.scripted_turn(1);
    assert_eq!(s.enemies.len(), 5);
    assert_eq!(s.enemies[4].serial, 6);
    assert_eq!(s.enemies[4].owner_serial, Some(1));
    assert_eq!(s.enemies[1].invasion.split_cd, 2);
    assert_eq!(s.enemies[0].invasion.instinct, 1);
    s.deal(4, 1000., Some(1));
    s.settle();
    s.scripted_turn(1);
    s.scripted_turn(1);
    assert_eq!(s.enemies.len(), 4);
    assert_eq!(s.enemies[1].invasion.split_cd, 0);
    assert_eq!((s.allies[0].wind_stacks, s.allies[0].wind_turns), (2, 3));
    s.deal(1, 1000., Some(1));
    s.settle();
    let hp = s.allies[0].hp;
    let energy = s.allies[0].energy;
    for _ in 0..4 {
        s.wind_tick(0);
    }
    assert_eq!((s.allies[0].hp, s.allies[0].energy), (hp - 30., energy));
    assert_eq!(s.allies[0].wind_stacks, 0);
}
