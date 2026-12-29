use super::*;
use std::time::{Duration, Instant};
#[derive(Default)]
pub(super) struct Stats {
    pub expanded: usize,
    calls: usize,
    trials: usize,
    improved: usize,
    time: Duration,
    pub replay: Duration,
}
impl Stats {
    pub fn solve<'a>(
        &mut self,
        s: &State<'a>,
        width: usize,
        limit: usize,
        cancel: &dyn Fn() -> bool,
    ) -> Result<State<'a>> {
        let start = Instant::now();
        let result = s.solve(width, limit, cancel).map_err(|_| Unsupported)?;
        self.time += start.elapsed();
        self.calls += 1;
        self.expanded += result.expanded;
        self.trials += result.trials;
        self.improved += usize::from(result.improved);
        Ok(result.state)
    }
    pub fn wire(&self) -> Value {
        json!({"expanded":self.expanded,"engine":"rust","threads":1,"nativeCalls":self.calls,"localTrials":self.trials,"localImproved":self.improved,"pythonOnly":0,"fallbacks":0,"kernelMs":self.time.as_micros() as f64/1000.,"bridgeMs":0,"replayMs":self.replay.as_micros() as f64/1000.})
    }
}
pub(super) fn budget(name: &str) -> Result<(usize, usize, usize, usize)> {
    match name {
        "fast" => Ok((8, 3, 1800, 2)),
        "balanced" => Ok((22, 7, 7000, 4)),
        "deep" => Ok((60, 18, 24000, 8)),
        _ => Err(Invalid("未知搜索预算")),
    }
}
pub(super) fn tape(s: &State<'_>) -> Value {
    json!(s.line.iter().map(|c| c.text(s.job)).collect::<Vec<_>>())
}
fn reason(s: &State<'_>, cmd: &str) -> String {
    if s.end != End::Playing {
        return if s.end == End::Timeout {
            "已到时限"
        } else {
            "战斗已结束"
        }
        .into();
    }
    if cmd == "wait" {
        return "已进入队员回合，不能留大推进".into();
    }
    // The original line has already been fully validated.
    let mut parts = cmd.split(':');
    let id = parts.next().unwrap();
    let kind = parts.next().unwrap();
    let key = parts.next().unwrap();
    let i = s.job.team.iter().position(|u| u.id == id).unwrap();
    if s.allies[i].hp <= 0. {
        return "行动角色已倒下".into();
    }
    if s.job.model == 4 && s.paused(i) {
        return "角色正在暂停行动".into();
    }
    if kind == "skill" && !s.skill_available(i) {
        return "当前形态无法施放战技".into();
    }
    if kind == "ult" && !s.ready(i) {
        return "终结技能量不足".into();
    }
    if kind != "ult" && s.active != Some(i) {
        return if s.active.is_some() {
            "当前行动人已改变"
        } else {
            "需要先处理终结技窗口"
        }
        .into();
    }
    if let Some(n) = kind
        .strip_prefix("basic")
        .and_then(|x| x.parse::<usize>().ok())
    {
        if n > s.sp as usize + s.allies[i].meter {
            return "战技点与逆鳞不足".into();
        }
    }
    if kind == "skill" && s.sp < s.cost(i, star_engine::Action::Skill) {
        return "战技点不足".into();
    }
    format!("原目标 {} 已不可选", key.to_uppercase())
}
impl Lab {
    pub(super) fn edit_axis(
        &self,
        q: &Value,
        states: &[State<'_>],
        node: usize,
        at: usize,
        mut root: State<'_>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let edit = &q["edit"];
        let mode = text(edit, "mode", "inspect")?;
        let mut lines = q["lines"].clone();
        let original_line = array(&q["lines"][node])?;
        let mut kept = 0;
        let mut conflict = Value::Null;
        let mut search = Value::Null;
        if matches!(mode, "replace" | "insert") {
            let replacement = edit["command"].as_str().unwrap_or_default();
            if !root
                .choices()
                .iter()
                .any(|c| c.text(root.job) == replacement)
            {
                return Err(Invalid("此时不能执行该指令，请重新选择"));
            }
            if mode == "insert" && !replacement.contains(":ult:") {
                return Err(Invalid("只有终结技可以插入"));
            }
            if mode == "insert" && original_line.len() >= 640 {
                return Err(Invalid("插入后超出步数上限"));
            }
            play(&mut root, &edit["command"])?;
            for (i, c) in original_line
                .iter()
                .enumerate()
                .skip(at + usize::from(mode == "replace"))
            {
                if play(&mut root, c).is_err() {
                    conflict = json!({"step":i+1,"reason":reason(&root,c.as_str().unwrap())});
                    break;
                }
                kept += 1;
            }
        } else if mode != "optimize" {
            return Err(Invalid("未知排轴操作"));
        }
        if mode == "optimize" || edit["continue"] == true {
            let name = text(edit, "budget", "balanced")?;
            let (_, width, limit, _) = budget(name)?;
            let mut stats = Stats::default();
            let best = stats.solve(&root, width, limit, cancel)?;
            let mut chosen = tape(&best);
            if states.len() == 3 && root.job.maze {
                let future = &states[node + 1..];
                let reserved: usize = future.iter().map(|s| s.rounds).sum();
                let protect = future.iter().any(|s| !s.line.is_empty());
                let mut job = root.job.clone();
                job.rounds = job.rounds.saturating_sub(reserved);
                if best.rounds >= job.rounds {
                    let mut clipped = job.open().map_err(|_| Unsupported)?;
                    for cmd in array(&chosen)? {
                        if clipped.end != End::Playing {
                            break;
                        }
                        play(&mut clipped, cmd)?;
                    }
                    chosen = tape(&clipped);
                    if protect && clipped.end == End::Timeout {
                        chosen.as_array_mut().unwrap().pop();
                    }
                    if array(&chosen)?.len() < root.line.len() {
                        return Err(Invalid("其他关已占用剩余轮数，不能继续搜索；原轴已保留"));
                    }
                }
            }
            lines[node] = chosen;
            search = stats.wire();
            search["budget"] = name.into();
        } else {
            lines[node] = tape(&root);
        }
        let original = self.execute(Operation::Run, q)?;
        let mut request = q.clone();
        request["lines"] = lines;
        let start = Instant::now();
        let candidate = self.execute(Operation::Run, &request)?;
        if !search.is_null() {
            search["replayMs"] = json!(start.elapsed().as_micros() as f64 / 1000.)
        }
        let new_line = array(&request["lines"][node])?;
        let first = original_line
            .iter()
            .zip(new_line)
            .position(|(a, b)| a != b)
            .or_else(|| {
                (original_line.len() != new_line.len())
                    .then_some(original_line.len().min(new_line.len()))
            })
            .map(|i| i + 1);
        let old = &original["states"][node];
        Ok(
            json!({"lines":request["lines"],"original":original["result"],"originalNode":old["av"],"originalDamage":old["damage"],"originalOutcome":old["outcome"],"result":candidate["result"],"state":candidate["states"][node],"kept":kept,"conflict":conflict,"search":search,"firstChanged":first}),
        )
    }
}
