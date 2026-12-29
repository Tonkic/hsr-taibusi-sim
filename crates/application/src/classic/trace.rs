use super::*;
// Non-overlapping partials and final half-even correction for the legacy fsum metrics.
pub(crate) fn fsum(xs: impl Iterator<Item = f64>) -> f64 {
    let mut parts: Vec<f64> = vec![];
    for mut x in xs {
        let mut n = 0;
        for i in 0..parts.len() {
            let mut y = parts[i];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0. {
                parts[n] = lo;
                n += 1;
            }
            x = hi;
        }
        parts.truncate(n);
        if x != 0. {
            parts.push(x);
        }
    }
    let mut hi = parts.pop().unwrap_or_default();
    while let Some(y) = parts.pop() {
        let x = hi;
        hi = x + y;
        let lo = y - (hi - x);
        if lo != 0. {
            if parts
                .last()
                .is_some_and(|v| v.is_sign_positive() == lo.is_sign_positive())
            {
                let step = 2. * lo;
                let rounded = hi + step;
                if rounded - hi == step {
                    hi = rounded;
                }
            }
            break;
        }
    }
    hi
}
fn amount(e: &Value) -> f64 {
    e["amount"].as_f64().unwrap_or_default()
}
pub(super) fn frames(scene: &Scenario, result: &Value) -> Value {
    let events = result["events"].as_array().unwrap();
    let mut team = json!({});
    for m in &scene.team {
        team[&m.id] = json!({"hp":m.build.stats.hp,"energy":m.energy,"damage":0});
    }
    let (mut hp, mut tough, mut slow) = (scene.enemy.hp, scene.enemy.toughness, false);
    let mut rows = vec![
        json!({"av":0,"end":0,"sp":scene.sp,"damage":0,"heal":0,"breaks":0,"team":team,"hp":hp,"toughness":tough,"slow":slow}),
    ];
    let (mut begin, mut breaks, mut heal) = (0, 0, 0.);
    let healing = |e: &Value| matches!(e["kind"].as_str(), Some("heal" | "regen"));
    for (i, e) in events.iter().enumerate() {
        let kind = e["kind"].as_str().unwrap();
        let actor = e["actor"].as_str().unwrap();
        if let Some(t) = e["toughness"].as_f64() {
            tough = t;
        }
        match kind {
            "damage" | "dot" | "break" => {
                hp = e["enemy_hp"].as_f64().unwrap();
                breaks += usize::from(kind == "break");
                team[actor]["damage"] = json!(team[actor]["damage"].as_f64().unwrap() + amount(e));
            }
            "heal" | "regen" | "incoming" => {
                let to = e["target"].as_str().unwrap();
                team[to]["hp"] = e["hp"].clone();
                if healing(e) {
                    heal += amount(e);
                } else {
                    team[to]["energy"] = e["energy"].clone();
                }
            }
            "energy" => team[actor]["energy"] = e["energy"].clone(),
            "slow" => slow = true,
            "expire_slow" => slow = false,
            _ => (),
        }
        if let Some(next) = events.get(i + 1) {
            let n = next["kind"].as_str().unwrap();
            if !matches!(n, "cast" | "incoming" | "dot" | "regen" | "recover")
                || (kind == "recover" && n == "incoming")
            {
                continue;
            }
        }
        let action = &events[begin..=i];
        let head = &action[usize::from(action.len() > 1 && action[0]["kind"] == "recover")];
        let category = if head["kind"] == "incoming" {
            "incoming"
        } else if action.iter().any(healing) {
            "heal"
        } else {
            "attack"
        };
        rows.push(json!({"begin":begin,"end":i+1,"av":e["av"],"sp":e["sp"],"kind":category,"actor":head["actor"],"label_key":head.get("action").unwrap_or(&head["kind"]),"value":fsum(action.iter().map(amount)),"broke":action.iter().any(|a|a["kind"]=="break"),"crit":action.iter().any(|a|a["crit"]==true),"damage":scene.enemy.hp-hp,"heal":heal,"breaks":breaks,"hp":hp,"toughness":tough,"slow":slow,"team":team}));
        begin = i + 1;
    }
    let last = rows.last_mut().unwrap();
    last["damage"] = result["damage"].clone();
    last["heal"] = json!(fsum(events.iter().filter(|e| healing(e)).map(amount)));
    Value::Array(rows)
}
