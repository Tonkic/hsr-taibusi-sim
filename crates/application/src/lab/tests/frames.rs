//! Migration-only numerical oracle; no file is loaded by the service.
use super::*;
fn capture(s: &State<'_>) -> Value {
    let fx = |f: &star_engine::Effects| {
        Value::Object(
            f.items
                .iter()
                .map(|e| {
                    (
                        events::meta(e.key).0.to_owned(),
                        json!([e.value, e.turns, s.job.team[e.source].id]),
                    )
                })
                .collect(),
        )
    };
    let party: Vec<_> = s
        .allies
        .iter()
        .map(|a| {
            json!([
                a.hp,
                a.energy,
                a.dist,
                a.turns,
                a.charge,
                a.cooldown,
                a.penetration,
                a.extra,
                a.damage,
                a.healing,
                fx(&a.fx)
            ])
        })
        .collect();
    let runtime: Vec<_> = s
        .allies
        .iter()
        .map(|a| {
            json!([
                a.meter,
                a.summon,
                a.stack,
                a.used,
                a.stored,
                a.next,
                a.boosted,
                a.ults,
                a.moon,
                a.regen,
                a.moon_cd,
                a.permanent,
                a.team_atk,
                a.rate,
                a.cd,
                a.merit,
                a.mark,
                a.prior,
                a.saved,
                a.bless_kill,
                a.pending,
                a.advance_cd,
                a.follow_ready,
                a.extra_skill,
                a.extra_speed
            ])
        })
        .collect();
    let enemies: Vec<_> = s
        .enemies
        .iter()
        .map(|e| {
            json!([
                e.serial,
                e.phase,
                e.hp,
                e.tough,
                e.dist.is_finite().then_some(e.dist),
                e.crossed,
                fx(&e.fx)
            ])
        })
        .collect();
    json!({"party":party,"runtime":runtime,"enemies":enemies,"extended":s.enemies.iter().map(|e|e.extended).collect::<Vec<_>>(),"jokes":s.jokes,"sp":s.sp,"rng":s.rng,"av":s.av,"wave_av":s.wave_av,"wave":s.wave,"rounds":s.rounds,"damage":s.damage,"kills":s.kills,"breaks":s.breaks,"stacks":s.stacks,"spawned":s.spawned,"active":s.active.map(|i|&s.job.team[i].id),"outcome":view::outcome(s.end),"score":s.score().unwrap_or_default(),"progress":s.progress(),"choices":s.choices().iter().map(|c|c.text(s.job)).collect::<Vec<_>>()})
}
fn first(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) if x.keys().eq(y.keys()) => x
            .iter()
            .find_map(|(k, v)| first(v, &y[k], &format!("{path}.{k}"))),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (v, w))| first(v, w, &format!("{path}[{i}]"))),
        (Value::Number(x), Value::Number(y)) if x.as_f64() == y.as_f64() => None,
        _ if a == b => None,
        _ => Some(format!("{path} Rust {a} vs reference {b}")),
    }
}
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn full_precision() {
    let (lab, base) = setup();
    let mut cases = vec![];
    let frozen: Value = serde_json::from_str(include_str!(
        "../../../../../tests-rust/baseline/decisions.json"
    ))
    .unwrap();
    cases.push(json!({"case":"step","body":base,"frames":frozen["step"]}));
    if let Some(path) = std::env::var_os("STAR_TEST_FRAMES") {
        for file in std::env::split_paths(&path) {
            let mut set: Vec<Value> =
                serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            cases.append(&mut set);
        }
    }
    let mut count = 0;
    let mut errors = vec![];
    for case in cases {
        let q = &case["body"];
        let e = lab.encounter(q).unwrap();
        let stage = e
            .stage(q, if q["pin"] == lab.legacy { 1 } else { 2 })
            .unwrap();
        let fights = lab.fights(&e, &stage, q).unwrap();
        assert_eq!(fights.len(), array(&case["frames"]).unwrap().len());
        for (i, fight) in fights.iter().enumerate() {
            let mut s = fight.job.open().unwrap();
            let frames = array(&case["frames"][i]).unwrap();
            let commands = array(&q["lines"][i]).unwrap();
            assert_eq!(frames.len(), commands.len() + 1);
            for (j, expected) in frames.iter().enumerate() {
                if j > 0 {
                    play(&mut s, &commands[j - 1]).unwrap();
                }
                if let Some(diff) = first(&capture(&s), expected, "$") {
                    errors.push(format!("{}[{i}][{j}] {diff}", case["case"]));
                    break;
                }
                count += 1;
            }
        }
    }
    println!("{count} unrounded frames matched");
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
