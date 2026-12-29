//! Request-local cache of independent node trials. Only replay-verified tapes leave this module.
use super::{
    axis::{budget, tape, Stats},
    lineups::*,
    view::{outcome, round},
    *,
};
use star_engine::quality;
use std::{collections::HashMap, sync::Arc, time::Instant};
mod report;
type TrialRef = Arc<Trial>;
struct Trial {
    team: Team,
    line: Value,
    summary: Value,
    quality: (bool, i32, f64, i32, i32, f64),
    cycles: usize,
}
impl Trial {
    fn new(pool: &[Pick], team: &Team, s: &State<'_>) -> TrialRef {
        let summary = json!({"outcome":outcome(s.end),"side":s.job.side,"av":round(s.av,4),"cycles":s.rounds,"damage":round(s.damage,2),"progress":round(s.progress(),8),"score":s.score(),"kills":s.kills,"breaks":s.breaks,"fallen":s.allies.len()-s.living().count(),"gold":cost(pool,team)});
        Arc::new(Self {
            team: team.clone(),
            line: tape(s),
            summary,
            quality: quality(s),
            cycles: s.rounds,
        })
    }
    fn won(&self) -> bool {
        self.summary["outcome"] == "win"
    }
}
#[derive(Clone)]
struct Attempt {
    result: Value,
    raw: Vec<TrialRef>,
    nodes: Vec<TrialRef>,
    rank: [f64; 6],
    screen: Vec<f64>,
}
impl Attempt {
    fn better(&self, other: &Self) -> bool {
        (self.rank, &self.screen) > (other.rank, &other.screen)
    }
    fn lineup(&self) -> Lineup {
        self.raw.iter().map(|x| x.team.clone()).collect()
    }
}
fn rank(v: &Value) -> [f64; 6] {
    let n = |k: &str| v[k].as_f64().unwrap();
    if v["passed"] == true {
        [
            1.,
            -n("gold"),
            n("score"),
            -n("cycles"),
            -n("av"),
            -n("fallen"),
        ]
    } else {
        [
            0.,
            n("score"),
            n("progress"),
            -n("fallen"),
            -n("gold"),
            -n("av"),
        ]
    }
}
struct Planner<'a> {
    stage: &'a Stage,
    pool: Vec<Pick>,
    jobs: Vec<Job>,
    prefix: &'a [Value],
    reserved: Vec<usize>,
    stats: Stats,
    limit: usize,
    cancel: &'a dyn Fn() -> bool,
    cache: HashMap<(usize, Team, usize), TrialRef>,
    order: Vec<(usize, TrialRef)>,
}
impl Planner<'_> {
    fn job(&self, i: usize, team: &Team) -> Result<Job> {
        let mut j = self.jobs[i].clone();
        j.team = team.iter().map(|&k| self.pool[k].unit.clone()).collect();
        j.sp = Job::opening_sp(&j.team);
        prepare(&mut j.team, j.model).map_err(|_| Unsupported)?;
        Ok(j)
    }
    fn solve(&mut self, i: usize, team: &Team, width: usize) -> Result<TrialRef> {
        let key = (i, team.clone(), width);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let job = self.job(i, team)?;
        let root = replay(&job, array(&self.prefix[i])?, false)?;
        let s = self.stats.solve(&root, width, self.limit, self.cancel)?;
        let trial = Trial::new(&self.pool, team, &s);
        self.cache.insert(key, trial.clone());
        self.order.push((i, trial.clone()));
        Ok(trial)
    }
    fn evaluate(&mut self, teams: &Lineup, width: usize) -> Result<Attempt> {
        let raw = teams
            .iter()
            .enumerate()
            .map(|(i, t)| self.solve(i, t, width))
            .collect::<Result<_>>()?;
        self.assess(raw)
    }
    fn assess(&self, raw: Vec<TrialRef>) -> Result<Attempt> {
        if (self.cancel)() {
            return Err(Unsupported);
        }
        let shared = raw.len() == 3 && self.jobs[0].maze;
        let mut remaining = self.stage.rounds;
        let mut nodes = raw.clone();
        if shared && raw.iter().map(|t| t.cycles).sum::<usize>() >= remaining {
            for (i, node) in nodes.iter_mut().enumerate() {
                let protect = self.prefix[i + 1..]
                    .iter()
                    .any(|l| l.as_array().is_some_and(|a| !a.is_empty()));
                let allowance = remaining.saturating_sub(self.reserved[i + 1..].iter().sum());
                if node.cycles >= allowance && (allowance != self.stage.rounds || protect) {
                    let mut job = self.job(i, &node.team)?;
                    job.rounds = allowance;
                    let mut clipped = job.open().map_err(|_| Unsupported)?;
                    clipped.record = false;
                    for c in array(&node.line)? {
                        if clipped.end != End::Playing {
                            break;
                        }
                        play(&mut clipped, c)?;
                    }
                    let len = clipped.line.len();
                    if protect && clipped.end == End::Timeout && len > 0 {
                        job.rounds = self.stage.rounds;
                        clipped = replay(&job, &array(&node.line)?[..len - 1], false)?;
                    }
                    if clipped.line.len() < array(&self.prefix[i])?.len() {
                        return Err(Invalid("三关共享轮数已用尽，请先撤回超出预算的行动"));
                    }
                    *node = Trial::new(&self.pool, &node.team, &clipped);
                }
                remaining = remaining.saturating_sub(node.cycles);
            }
        }
        let mut summaries: Vec<_> = nodes.iter().map(|t| t.summary.clone()).collect();
        if remaining == 0 {
            for summary in &mut summaries {
                if summary["outcome"] == "playing" {
                    summary["outcome"] = "exhausted".into()
                }
            }
        }
        let result = judge(self.stage, &summaries);
        let rank = rank(&result);
        let mut screen = rank.to_vec();
        if shared && self.stage.model >= 2 && result["passed"] == false {
            let p = raw.iter().map(|t| t.quality.2);
            let merit = star_engine::sum(p.clone()) / 3. + 0.35 * p.fold(1., f64::min)
                - 0.05
                    * raw
                        .iter()
                        .filter(|t| t.summary["outcome"] == "loss")
                        .count() as f64;
            screen[1] = raw.iter().filter(|t| t.won()).count() as f64;
            screen.insert(2, merit);
        }
        Ok(Attempt {
            result,
            raw,
            nodes,
            rank,
            screen,
        })
    }
    fn wider(&mut self, i: usize, x: &TrialRef) -> Result<TrialRef> {
        if !x.won() {
            let y = self.solve(i, &x.team, 32)?;
            if y.quality > x.quality {
                return Ok(y);
            }
        }
        Ok(x.clone())
    }
    fn tier(&mut self, teams: &[Lineup], width: usize, shortlist: usize) -> Result<Attempt> {
        let mut attempts = teams
            .iter()
            .map(|l| self.evaluate(l, 0))
            .collect::<Result<Vec<_>>>()?;
        attempts.sort_by(|a, b| b.screen.partial_cmp(&a.screen).unwrap());
        let mut best = 0;
        for i in 1..attempts.len() {
            if attempts[i].better(&attempts[best]) {
                best = i
            }
        }
        let mut refine: Vec<_> = (0..shortlist.min(attempts.len())).collect();
        if !refine.contains(&best) {
            *refine.last_mut().unwrap() = best;
        }
        for idx in refine {
            let next = self.evaluate(&attempts[idx].lineup(), width)?;
            if next.better(&attempts[best]) {
                best = attempts.len()
            }
            attempts.push(next)
        }
        let mut current = attempts[best].clone();
        if width == 18 && self.jobs[0].zero && current.result["passed"] == false {
            attempts.sort_by(|a, b| b.screen.partial_cmp(&a.screen).unwrap());
            for row in attempts.iter().take(4) {
                let raw = row
                    .raw
                    .iter()
                    .enumerate()
                    .map(|(i, x)| self.wider(i, x))
                    .collect::<Result<_>>()?;
                let next = self.assess(raw)?;
                if next.better(&current) {
                    current = next
                }
            }
        }
        Ok(current)
    }
    fn combine(
        &self,
        options: &[Vec<TrialRef>],
        cap: usize,
        best: &mut Attempt,
        chosen: &mut Vec<TrialRef>,
        used: u128,
        cheaper: bool,
    ) -> Result<()> {
        if (self.cancel)() {
            return Err(Unsupported);
        }
        if chosen.len() == options.len() {
            if !cheaper
                && rank(&judge(
                    self.stage,
                    &chosen.iter().map(|x| x.summary.clone()).collect::<Vec<_>>(),
                )) <= best.rank
            {
                return Ok(());
            }
            let next = self.assess(chosen.clone())?;
            if if cheaper {
                next.rank > best.rank
            } else {
                next.better(best)
            } {
                *best = next
            }
            return Ok(());
        }
        for trial in &options[chosen.len()] {
            let m = mask(&self.pool, &trial.team);
            let price = cost(&self.pool, &trial.team);
            if m & used != 0 || price > cap {
                continue;
            }
            chosen.push(trial.clone());
            self.combine(options, cap - price, best, chosen, used | m, cheaper)?;
            chosen.pop();
        }
        Ok(())
    }
    fn winners(&self, cap: usize, best: &mut Attempt) -> Result<()> {
        let mut options: Vec<Vec<TrialRef>> = vec![vec![]; self.jobs.len()];
        for (i, x) in &self.order {
            if !x.won() || x.summary["fallen"] != 0 {
                continue;
            }
            let group = &mut options[*i];
            if let Some(old) = group.iter_mut().find(|y| {
                mask(&self.pool, &x.team) == mask(&self.pool, &y.team)
                    && x.summary["gold"] == y.summary["gold"]
            }) {
                if x.quality.5 > old.quality.5 {
                    *old = x.clone()
                }
            } else {
                group.push(x.clone())
            }
        }
        if options.iter().all(|o| !o.is_empty()) {
            self.combine(&options, cap, best, &mut vec![], 0, false)?
        }
        Ok(())
    }
    fn downgrade(&mut self, width: usize, best: &mut Attempt) -> Result<usize> {
        if self.pool.iter().all(|p| p.variant == 0) {
            return Ok(0);
        }
        let mut count = 0;
        let mut options = vec![];
        for (i, x) in best.raw.iter().enumerate() {
            let mut list = vec![x.clone()];
            for bits in 0..1usize << x.team.len() {
                let alt = x
                    .team
                    .iter()
                    .enumerate()
                    .map(|(j, &k)| {
                        k - self.pool[k].variant + ((bits >> (x.team.len() - j - 1)) & 1)
                    })
                    .collect::<Team>();
                if cost(&self.pool, &alt) >= cost(&self.pool, &x.team) {
                    continue;
                }
                count += 1;
                let mut t = self.solve(i, &alt, width)?;
                if self.jobs[i].zero && width == 18 {
                    t = self.wider(i, &t)?
                }
                list.push(t)
            }
            options.push(list)
        }
        self.combine(&options, usize::MAX, best, &mut vec![], 0, true)?;
        Ok(count)
    }
}
impl Lab {
    pub(super) fn plan(
        &self,
        e: &Encounter<'_>,
        stage: &Stage,
        q: &Value,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let start = Instant::now();
        let allowed = self.pool(stage, q, e.season.id == "1037")?;
        let (depth, width, limit, mut shortlist) = budget(text(q, "budget", "balanced")?)?;
        let sides = stage.sides.len();
        let cap = integer(q.get("cap"), 8, 0, if sides == 3 { 144 } else { 96 })? as usize;
        let auto = q
            .get("auto")
            .map_or(Ok(false), |v| v.as_bool().ok_or(Invalid("无效搜索模式")))?;
        let empty = vec![json!([]); sides];
        let prefix = match q.get("lines").map(array).transpose()? {
            None | Some([]) => empty.as_slice(),
            Some(a) => a,
        };
        if auto
            && prefix
                .iter()
                .any(|x| !x.as_array().is_some_and(Vec::is_empty))
        {
            return Err(Invalid("换队搜索必须从开局开始"));
        }
        if allowed.len() > 128 || (auto && allowed.len() > 20) {
            return Err(Invalid("自动配队最多 20 名候选，请缩小角色池"));
        }
        let mut pool = vec![];
        for (i, (id, variants)) in allowed.into_iter().enumerate() {
            let entry = &self.roster.0[&id];
            for (variant, (unit, display)) in variants.into_iter().enumerate() {
                let cost = display["gold"].as_u64().unwrap() as usize;
                pool.push(Pick {
                    unit,
                    variant,
                    cost,
                    role: entry.role,
                    bit: 1 << i,
                });
            }
        }
        let jobs = stage
            .sides
            .iter()
            .map(|&side| self.spec(e, stage, q, side, vec![]))
            .collect::<Result<Vec<_>>>()?;
        let mut fixed = vec![];
        let mut price = 0;
        if !auto {
            self.fights(e, stage, q)?;
            for t in array(&q["teams"])? {
                let mut team = vec![];
                for p in array(t)? {
                    let variant = integer(p.get("variant"), 0, 0, 1)? as usize;
                    team.push(
                        pool.iter()
                            .position(|v| v.variant == variant && p["id"] == v.unit.id)
                            .ok_or(Unsupported)?,
                    );
                }
                price += cost(&pool, &team);
                fixed.push(team)
            }
            if price > cap {
                return Err(Message(format!("当前队伍需要 {price} 金，超过上限")));
            }
        }
        if prefix.len() != sides {
            return Err(Invalid("操作轴与节点数不符"));
        }
        let mut reserved = vec![0; sides];
        if !auto && sides == 3 && jobs[0].maze {
            let mut check = q.clone();
            check["lines"] = json!(prefix);
            let r = self.execute(Operation::Run, &check)?;
            for (i, x) in reserved.iter_mut().enumerate() {
                *x = r["states"][i]["cycles"].as_u64().unwrap() as usize
            }
        }
        let groups = if auto {
            Some(Groups::new(&pool, &jobs, cap, depth, cancel)?)
        } else {
            None
        };
        let zero = jobs[0].zero;
        if zero {
            shortlist *= 2
        }
        let mut p = Planner {
            stage,
            pool,
            jobs,
            prefix,
            reserved,
            stats: Stats::default(),
            limit,
            cancel,
            cache: HashMap::new(),
            order: vec![],
        };
        let mut tiers = vec![];
        let mut best = None;
        for gold in price..=cap {
            if cancel() {
                return Err(Unsupported);
            }
            let teams = if let Some(g) = &groups {
                g.tier(gold)
            } else {
                vec![fixed.clone()]
            };
            if teams.is_empty() {
                continue;
            }
            let mut current = p.tier(&teams, width, shortlist)?;
            if auto && zero && sides >= 2 {
                p.winners(gold, &mut current)?
            }
            tiers.push(json!({"gold":gold,"teams":teams.len(),"refined":shortlist.min(teams.len()),"best":current.result}));
            let passed = current.result["passed"] == true;
            if best.as_ref().is_none_or(|prev| current.better(prev)) {
                best = Some(current)
            }
            if passed || !auto {
                break;
            }
        }
        let mut best = best.ok_or(Invalid("金数上限内没有可用配队，请扩大角色池或调整金数"))?;
        let downgrades = if auto && best.result["passed"] == true && best.result["gold"] != 0 {
            p.downgrade(width, &mut best)?
        } else {
            0
        };
        let mut request = q.clone();
        request["teams"] = Value::Array(
            best.nodes
                .iter()
                .map(|t| {
                    Value::Array(
                        t.team
                            .iter()
                            .map(|&i| json!({"id":p.pool[i].unit.id,"variant":p.pool[i].variant}))
                            .collect(),
                    )
                })
                .collect(),
        );
        request["lines"] = Value::Array(best.nodes.iter().map(|t| t.line.clone()).collect());
        let replay_start = Instant::now();
        let mut verified = self.execute(Operation::Run, &request)?;
        p.stats.replay += replay_start.elapsed();
        if best.result != verified["result"] {
            return Err(Invalid("行动轴复算不一致，未采用结果"));
        }
        let exhausted = sides == 3 && p.jobs[0].maze && best.result["cycles"] == stage.rounds;
        for (i, x) in best.nodes.iter().enumerate() {
            for (key, value) in x.summary.as_object().unwrap() {
                let actual = &verified["states"][i][key];
                if actual != value
                    && !(exhausted
                        && key == "outcome"
                        && value == "playing"
                        && actual == "exhausted")
                {
                    return Err(Invalid("节点结果复算失败"));
                }
            }
        }
        let trials = best
            .raw
            .iter()
            .zip(&best.nodes)
            .map(|(x, y)| {
                let mut row = x.summary.clone();
                row["steps"] = x.line.as_array().unwrap().len().into();
                row["clipped"] = (x.line != y.line).into();
                row
            })
            .collect::<Vec<_>>();
        let mut search = p.stats.wire();
        let details = json!({"diagnosis":report::diagnose(stage,&verified),"resultRank":best.rank,"nodeTrials":trials,"auto":auto,"tiers":tiers,"downgrades":downgrades,"elapsed":round(start.elapsed().as_secs_f64(),3),"verified":true,"minimum":auto&&best.result["passed"]==true&&best.result["gold"]==0});
        search
            .as_object_mut()
            .unwrap()
            .extend(details.as_object().unwrap().clone());
        verified["search"] = search;
        verified["teams"] = request["teams"].take();
        verified["lines"] = request["lines"].take();
        Ok(verified)
    }
}
