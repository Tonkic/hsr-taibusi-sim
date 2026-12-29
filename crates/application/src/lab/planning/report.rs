use super::*;
fn grouped(n: f64) -> String {
    let mut x = format!("{n:.0}");
    let mut i = x.len();
    while i > 3 {
        i -= 3;
        x.insert(i, ',')
    }
    x
}
pub(super) fn diagnose(stage: &Stage, run: &Value) -> Value {
    let states = run["states"].as_array().unwrap();
    let r = &run["result"];
    let mut notes: Vec<String> = vec![];
    if r["passed"] == false {
        for s in states {
            let why = match s["outcome"].as_str().unwrap() {
                "exhausted" => "共享轮数已用尽",
                "loss" => "全员倒下",
                "timeout" => "到达时限",
                "playing" => "达到搜索步数上限",
                _ => continue,
            };
            notes.push(format!(
                "第 {} 关{why} · 第 {}/{} 波 · {} 有效伤害",
                s["side"].as_u64().unwrap() + 1,
                s["wave"],
                s["waves"],
                grouped(s["damage"].as_f64().unwrap())
            ));
        }
        if stage.wire["mode"] != "maze" && stage.wire["scope"] != "single" {
            let difference = stage.target as f64 - r["score"].as_f64().unwrap();
            if difference > 0. {
                notes.push(format!("距目标还差约 {} 分", grouped(difference)))
            }
        }
        if r["fallen"] != 0 {
            notes.push(format!("共 {} 人倒下", r["fallen"]))
        }
    }
    match stage.wire["period"].as_str() {
        Some("1037") if stage.wire["turbulence"] == 0 => {
            notes.push("紊流真实伤害未核定，当前每段按 0 计算".into())
        }
        Some("2028") => notes.push("仅累积笑点及额外战意，未结算阿哈时刻和战意汹涌伤害".into()),
        Some("3023") => notes.push("坚防和阶段生命已计，未模拟战甲、召唤与副战场脚本".into()),
        _ => (),
    }
    let actors: Vec<_> = states
        .iter()
        .flat_map(|s| s["party"].as_array().unwrap())
        .collect();
    let steps = states
        .iter()
        .map(|s| s["commands"].as_array().unwrap().len())
        .sum::<usize>();
    let mut missing = vec![];
    let mut incomplete = vec![];
    let mut relics = 0;
    for a in &actors {
        let name = a["name"].as_str().unwrap();
        if a["coneId"].is_null() {
            missing.push(name)
        }
        let n = a["relics"].as_u64().unwrap();
        relics += n;
        if n < 6 {
            incomplete.push(name)
        }
    }
    if !missing.is_empty() {
        notes.push(format!("未装备光锥：{}", missing.join("、")))
    }
    if !incomplete.is_empty() {
        notes.push(format!("遗器未齐：{}", incomplete.join("、")))
    }
    json!({"steps":steps,"source":actors[0]["source"],"cones":actors.len()-missing.len(),"members":actors.len(),"relics":relics,"notes":notes})
}
