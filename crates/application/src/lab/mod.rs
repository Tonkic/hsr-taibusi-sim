//! Deterministic replay, compiled only from pinned local inputs and player decisions.
pub(crate) mod allocation;
use star_domain::equipment::BuildSource;
use std::sync::Arc;
mod axis;
mod encounter;
mod events;
mod lineups;
mod planning;
mod view;
use crate::{
    archive_time,
    content::{battle::prepare, Roster, DEFAULTS},
};
use encounter::{Encounter, Stage};
use serde_json::{json, Value};
use star_domain::archive::Archive;
use star_engine::{End, Failure, Job, State};
use std::{collections::BTreeSet, time::SystemTime};

#[derive(Debug, PartialEq)]
pub enum Error {
    Invalid(&'static str),
    Illegal(usize),
    Message(String),
    Unsupported,
}
use Error::*;
impl From<crate::equipment::Invalid> for Error {
    fn from(e: crate::equipment::Invalid) -> Self {
        Message(format!("Invalid build: {e:?}"))
    }
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, PartialEq)]
pub enum Operation {
    Options,
    Run,
    Axis,
    Plan,
    Allocate,
}
pub struct Lab {
    db: Arc<dyn BuildSource + Send + Sync>,
    roster: Roster,
    archive: Archive,
    pin: String,
    legacy: String,
    extended: String,
    fourth: String,
}
struct Fight {
    job: Job,
    party: Vec<Value>,
}
fn integer(value: Option<&Value>, default: u32, min: u32, max: u32) -> Result<u32> {
    let n = match value {
        None => default,
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(Invalid("应为范围内的整数"))?,
    };
    if (min..=max).contains(&n) {
        Ok(n)
    } else {
        Err(Invalid("整数超出允许范围"))
    }
}
fn text<'a>(v: &'a Value, k: &str, default: &'a str) -> Result<&'a str> {
    v.get(k)
        .map_or(Ok(default), |x| x.as_str().ok_or(Invalid("应为字符串")))
}
fn array(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or(Invalid("数据应为数组"))
}
fn play(s: &mut State<'_>, cmd: &Value) -> Result<()> {
    s.play(cmd.as_str().unwrap_or_default())
        .map_err(|e| match e {
            Failure::Illegal => Illegal(s.line.len() + 1),
            Failure::Unsupported => Unsupported,
        })
}
fn replay<'a>(job: &'a Job, commands: &[Value], limited: bool) -> Result<State<'a>> {
    if commands.len() > 640 {
        return Err(Invalid("操作轴超过安全步数限制"));
    }
    let mut s = job.open().map_err(|_| Unsupported)?;
    for cmd in commands {
        if limited && s.end != End::Playing {
            return Err(Invalid("三关共享轮数已用尽，请先撤回超出预算的行动"));
        }
        play(&mut s, cmd)?;
    }
    Ok(s)
}
impl Lab {
    pub fn new(
        roster: Roster,
        archive: Archive,
        db: Arc<dyn BuildSource + Send + Sync>,
        archive_hash: &str,
    ) -> Self {
        let suffix = format!("{}:{archive_hash}", db.snapshot());
        // Bind the fourth model's replay to the rules as well as the archive.
        use sha2::{Digest, Sha256};
        let revision = Sha256::digest(format!("model4:combat-8:{archive_hash}"));
        let fourth = format!("4:{}:{revision:x}", db.snapshot());
        Self {
            db,
            roster,
            archive,
            pin: format!("2:{suffix}"),
            legacy: format!("1:{suffix}"),
            extended: format!("3:{suffix}"),
            fourth,
        }
    }
    fn pool(
        &self,
        stage: &Stage,
        q: &Value,
        stack: bool,
    ) -> Result<std::collections::BTreeMap<String, Vec<(star_engine::Unit, Value)>>> {
        let mut pool = BTreeSet::new();
        let known =
            |id: &str| self.roster.0.contains_key(id) && crate::content::admitted(id, stage.model);
        let legacy_error = Invalid("旧版推演不支持该角色或星魂配置");
        if let Some(ids) = q.get("pool") {
            for id in array(ids)? {
                let id = id.as_str().ok_or(Invalid("角色池格式错误"))?;
                if stage.model == 1 && !known(id) {
                    return Err(legacy_error);
                }
                if !known(id) || !pool.insert(id) {
                    return Err(Invalid("角色池包含重复或未支持的角色"));
                }
            }
        }
        if let Some(ranks) = q.get("eidolons") {
            let ranks = ranks.as_object().ok_or(Invalid("星魂配置错误"))?;
            if stage.model == 1 && !ranks.is_empty() {
                return Err(legacy_error);
            }
            for (id, rank) in ranks {
                if !known(id) {
                    return Err(Invalid("未知星魂角色"));
                }
                integer(Some(rank), 0, 0, 6)?;
            }
        }
        let inventory = match text(q, "equipment", "example")? {
            "example" => false,
            "inventory" => true,
            _ => return Err(Invalid("未知配装来源")),
        };
        // Fixed model-4 fights need only the deployed members, not 101 loadouts.
        // Explicit pools remain strict; automatic planning must not infer candidates.
        if stage.model == 4 && q.get("pool").is_none() && q["auto"] != true {
            for team in array(&q["teams"])? {
                for pick in array(team)? {
                    let id = text(pick, "id", "")?;
                    if !known(id) || !pool.insert(id) {
                        return Err(Invalid("队伍重复用人或不在可用角色池中"));
                    }
                }
            }
        } else if q.get("pool").is_none() {
            pool.extend(
                self.roster
                    .0
                    .keys()
                    .map(String::as_str)
                    .filter(|id| known(id)),
            );
        }
        if inventory
            && (q.get("worn").is_some_and(|v| !v.is_object())
                || pool.iter().any(|&id| !q["worn"][id].is_object()))
        {
            return Err(Invalid("缺少所选角色的库存记录"));
        }
        let mut compiled = std::collections::BTreeMap::new();
        for id in pool {
            let entry = &self.roster.0[id];
            let mut variants = vec![];
            if inventory {
                let worn = &q["worn"][id];
                if crate::equipment::build::key(&worn["id"]).as_deref() != Ok(id) {
                    return Err(Invalid("库存角色与配装不一致"));
                }
                let rank = if stage.model == 1 {
                    0
                } else {
                    integer(worn.get("eidolon"), 0, 0, 6)? as u8
                };
                let mut spec = crate::equipment::inventory::baseline(self.db.as_ref(), id)?;
                if let Some(relics) = worn.get("relics") {
                    array(relics)?;
                    spec["relics"] = relics.clone();
                }
                spec["cone"] = worn["cone"].clone();
                let build = crate::equipment::build::compile(self.db.as_ref(), &spec)?;
                let gear = crate::content::battle::Worn {
                    build,
                    spec,
                    t: self.db.tables(),
                    copies: q["countBy"] == "copy",
                };
                variants.push(
                    entry
                        .unit(0, rank, stage.model, stack, Some(&gear))
                        .map_err(|_| Unsupported)?,
                );
            } else {
                let rank = integer(q["eidolons"].get(id), 0, 0, 6)? as u8;
                for variant in 0..2 {
                    variants.push(
                        entry
                            .unit(variant, rank, stage.model, stack, None)
                            .map_err(|_| Unsupported)?,
                    );
                }
            }
            compiled.insert(id.to_string(), variants);
        }
        Ok(compiled)
    }
    fn fights(&self, e: &Encounter<'_>, stage: &Stage, q: &Value) -> Result<Vec<Fight>> {
        let pool = self.pool(stage, q, e.season.id == "1037")?;
        let teams = array(&q["teams"])?;
        if teams.len() != stage.sides.len() {
            return Err(Invalid("请选择每个节点的队伍"));
        }
        let mut seen = BTreeSet::new();
        let mut fights = vec![];
        for (&side, picks) in stage.sides.iter().zip(teams) {
            let picks = array(picks)?;
            if !(1..=4).contains(&picks.len()) {
                return Err(Invalid("每队限 1–4 人"));
            }
            let mut team = vec![];
            let mut party = vec![];
            for p in picks {
                let id = text(p, "id", "")?;
                if !pool.contains_key(id) || !seen.insert(id) {
                    return Err(Invalid("队伍重复用人或不在可用角色池中"));
                }
                let variant = integer(p.get("variant"), 0, 0, pool[id].len() as u32 - 1)? as usize;
                let (u, display) = pool[id][variant].clone();
                team.push(u);
                party.push(display);
            }
            prepare(&mut team, stage.model).map_err(|_| Unsupported)?;
            fights.push(Fight {
                job: self.spec(e, stage, q, side, team)?,
                party,
            });
        }
        Ok(fights)
    }
    pub fn execute(&self, op: Operation, q: &Value) -> Result<Value> {
        self.execute_controlled(op, q, &|| false)
    }
    pub fn execute_controlled(
        &self,
        op: Operation,
        q: &Value,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let obj = q.as_object().ok_or(Invalid("请求应为对象"))?;
        if op == Operation::Options && (q == &json!({"model":3}) || q == &json!({"model":4})) {
            let full = q["model"] == 4;
            if !self.roster.expanded() || (full && !self.roster.full()) {
                return Err(Unsupported);
            }
            let mut v = self.options(&archive_time(SystemTime::now()).ok_or(Unsupported)?);
            v["pin"] = json!(if full { &self.fourth } else { &self.extended });
            v["roster"] = self.roster.for_model(if full { 4 } else { 3 });
            return Ok(v);
        }
        if op == Operation::Options && obj.is_empty() {
            return Ok(self.options(&archive_time(SystemTime::now()).ok_or(Unsupported)?));
        }
        if op == Operation::Axis && !q["edit"].is_object() {
            return Err(Invalid("缺少排轴操作"));
        }
        let e = self.encounter(q)?;
        if op == Operation::Options {
            return self.targets(&e);
        }
        let stage = e.stage(
            q,
            if q["pin"] == self.legacy {
                1
            } else if q["pin"] == self.fourth {
                4
            } else if q["pin"] == self.extended {
                3
            } else {
                2
            },
        )?;
        if op == Operation::Allocate {
            return self.allocate(&e, &stage, q, cancel);
        }
        if op == Operation::Plan {
            return self.plan(&e, &stage, q, cancel);
        }
        let (jobs, parties): (Vec<_>, Vec<_>) = self
            .fights(&e, &stage, q)?
            .into_iter()
            .map(|f| (f.job, f.party))
            .unzip();
        let mut fights = jobs;
        let empty = json!(vec![json!([]); fights.len()]);
        let lines = array(q.get("lines").unwrap_or(&empty))?;
        if lines.len() != fights.len() {
            return Err(Invalid("操作轴与队伍数不匹配"));
        }
        let shared = fights.len() == 3 && fights[0].maze;
        let mut remaining = stage.rounds;
        let mut states = vec![];
        for (fight, line) in fights.iter_mut().zip(lines) {
            let commands = array(line)?;
            let limited = shared && remaining < stage.rounds;
            if limited {
                replay(fight, commands, false)?;
                fight.rounds = remaining;
            }
            let state = replay(fight, commands, limited)?;
            if shared {
                remaining = remaining.saturating_sub(state.rounds)
            }
            states.push(state);
        }
        if op == Operation::Axis {
            let edit = &q["edit"];
            let node = integer(edit.get("node"), u32::MAX, 0, states.len() as u32 - 1)? as usize;
            let at = integer(edit.get("index"), u32::MAX, 0, 639)? as usize;
            let line = array(&lines[node])?;
            if at >= line.len() {
                return Err(Invalid("检查位置不在已提交操作轴内"));
            }
            let before = replay(states[node].job, &line[..at], false)?;
            if text(edit, "mode", "inspect")? != "inspect" {
                return self.edit_axis(q, &states, node, at, before, cancel);
            }
            let mut after = before.clone();
            play(&mut after, &line[at])?;
            return Ok(self.inspect(&before, &after));
        }
        if shared && remaining == 0 {
            for s in &mut states {
                if s.end == End::Playing {
                    s.end = End::Exhausted;
                    s.active = None;
                }
            }
        }
        let views: Vec<_> = states
            .iter()
            .zip(&parties)
            .zip(lines)
            .map(|((s, p), l)| self.view(s, l, p))
            .collect();
        let result = judge(&stage, &views);
        Ok(json!({"states":views,"stage":stage.wire,"result":result}))
    }
}
fn judge(stage: &Stage, states: &[Value]) -> Value {
    let complete = states.iter().all(|v| v["outcome"] != "playing");
    let won = states.iter().all(|v| v["outcome"] == "win");
    let sum = |k: &str| states.iter().filter_map(|v| v[k].as_u64()).sum::<u64>();
    let (cycles, fallen, score) = (sum("cycles"), sum("fallen"), sum("score"));
    let passed = if stage.wire["mode"] == "maze" {
        won && cycles <= stage.target as u64 && (fallen == 0 || stage.wire["goal"] == "clear")
    } else if stage.wire["scope"] == "single" {
        won
    } else {
        complete && score >= stage.target as u64 && !states.iter().any(|v| v["outcome"] == "loss")
    };
    let floats = |k: &str| star_engine::sum(states.iter().map(|v| v[k].as_f64().unwrap()));
    json!({"complete":complete,"passed":passed,"gold":sum("gold"),"cycles":cycles,"fallen":fallen,"score":score,"av":view::round(floats("av"),3),"rule":stage.rule,"full":states.len()>1,"progress":view::round(floats("progress")/states.len() as f64,6)})
}
#[cfg(test)]
mod tests;

pub fn coverage(lab: Option<&Lab>, id: &str, rank: u8) -> Value {
    let entry = lab.and_then(|l| l.roster.0.get(id));
    let mut models = vec![];
    let mut missing = Value::Null;
    for model in 1..=4 {
        if (model == 1 && rank != 0)
            || (model == 3 && !lab.is_some_and(|l| l.roster.expanded()))
            || (model == 4 && !lab.is_some_and(|l| l.roster.full()))
            || !crate::content::admitted(id, model)
        {
            continue;
        }
        if let Some((_, view)) = entry.and_then(|e| e.unit(0, rank, model, false, None).ok()) {
            models.push(model);
            missing = view["coverage"]["missing"].clone();
        }
    }
    json!({"models":models,"labAvailable":lab.is_some(),"classic":matches!(id,"1002"|"1105") && rank==0,"missingEidolons":missing})
}
