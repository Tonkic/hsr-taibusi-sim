use super::*;
use star_domain::archive::{Floor, Mode, Season, Wave};
use star_engine::{Job, Monster, Unit};
use std::cmp::Reverse;

fn blessings() -> Value {
    json!({"3023":[["气涌如山"],["膏腴之地","牵丝攀藤","博弈战场"],["才藻富赡","披坚执锐"]],"2028":[["狂想"],["狂想"],["狂想"]]})
}
pub(super) struct Encounter<'a> {
    pub season: &'a Season,
    pub floor: &'a Floor,
    pub extra: Option<&'a Floor>,
    pub seed: u32,
    pub turbulence: u32,
}
impl Lab {
    pub(super) fn options(&self, now: &str) -> Value {
        let mut seasons: Vec<_> = self.archive.seasons.iter().collect();
        seasons.sort_by_key(|s| {
            Reverse(
                s.start
                    .as_deref()
                    .filter(|x| !x.is_empty())
                    .or(s.end.as_deref()),
            )
        });
        let periods:Vec<_>=seasons.into_iter().map(|s|{
            let live=matches!((&s.start,&s.end),(Some(a),Some(b)) if !a.is_empty() && a.as_str()<=now && now<b.as_str());
            let floors=|star|s.levels.iter().filter(|l|l.extra==star).map(|l|l.number).collect::<Vec<_>>();
            json!({"id":s.id,"name":s.name,"mode":s.mode,"start":s.start,"end":s.end,"live":live,"floors":floors(false),"starFloors":floors(true)})
        }).collect();
        json!({"pin":self.pin,"legacyPin":self.legacy,"version":self.archive.version,"periods":periods,"defaults":DEFAULTS,
            "starTeams":[DEFAULTS[0],DEFAULTS[1],["1102","1009","1109","1003"]],"modes":{"maze":"混沌回忆","story":"虚构叙事","boss":"末日幻影"},
            "blessings":blessings(),"roster":self.roster.public()})
    }
    pub(super) fn encounter(&self, q: &Value) -> Result<Encounter<'_>> {
        let current = q["pin"] == self.pin
            || (q["pin"] == self.extended && self.roster.expanded())
            || (q["pin"] == self.fourth && self.roster.full());
        if !current && q["pin"] != self.legacy {
            return Err(Invalid("推演模型或数据已变，请重新载入推演配置"));
        }
        let id = match &q["period"] {
            Value::String(id) => id.clone(),
            Value::Number(n) if n.is_u64() => n.to_string(),
            _ => return Err(Invalid("未知的终局分期")),
        };
        let season = self
            .archive
            .seasons
            .iter()
            .find(|s| s.id == id)
            .ok_or(Invalid("未知的终局分期"))?;
        let number = integer(q.get("floor"), 0, 1, 30)? as u8;
        let find = |star| {
            season
                .levels
                .iter()
                .find(|l| l.number == number && l.extra == star)
        };
        let floor = find(false).ok_or(Invalid("无该常规关卡"))?;
        let extra = find(true);
        if floor.nodes.len() != 2 || extra.is_some_and(|l| l.nodes.len() != 1) {
            return Err(Invalid("关卡节点数量不完整"));
        }
        if let Some(b) = q.get("blessings") {
            let map = b.as_object().ok_or(Invalid("节点增益配置错误"))?;
            let allowed = blessings();
            for (k, v) in map {
                let side = match k.as_str() {
                    "0" => 0,
                    "1" => 1,
                    "2" => 2,
                    _ => return Err(Invalid("节点增益配置错误")),
                };
                let name = v.as_str().ok_or(Invalid("该节点不支持此增益"))?;
                if !name.is_empty()
                    && (!current
                        || !allowed[&id][side]
                            .as_array()
                            .is_some_and(|names| names.contains(v)))
                {
                    return Err(Invalid("该节点不支持此增益"));
                }
            }
        }
        if !matches!(text(q, "countBy", "item")?, "item" | "copy") {
            return Err(Invalid("未知金数口径"));
        }
        Ok(Encounter {
            season,
            floor,
            extra,
            seed: integer(q.get("seed"), 7, 0, i32::MAX as u32)?,
            turbulence: if id == "1037" {
                integer(q.get("turbulence"), 0, 0, 10_000_000)?
            } else {
                0
            },
        })
    }
    fn enemies(&self, w: &Wave) -> Result<Vec<Monster>> {
        let count = w.cap.filter(|&x| x > 0).unwrap_or(w.ids.len());
        w.ids
            .iter()
            .take(count)
            .map(|&id| {
                let m = self.archive.monsters.get(&id).ok_or(Unsupported)?;
                let p = w.stats.get(&id).ok_or(Unsupported)?;
                let bars = if m.phases.is_empty() {
                    vec![p.0.max(1)]
                } else {
                    m.phases
                        .iter()
                        .map(|r| ((p.0 as f64 * r).round_ties_even() as u64).max(1))
                        .collect()
                };
                Ok(Monster {
                    script: star_engine::EnemyScript::Basic,
                    id,
                    name: m.name.clone(),
                    level: w.level,
                    bars: bars.into_iter().map(|n| n as f64).collect(),
                    speed: p.1.unwrap_or_default(),
                    tough: p.2.unwrap_or_default(),
                    armor: p.5,
                    elements: m.weak.clone(),
                    attack: p.4,
                    resist: p.3 / 100.,
                    elite: !matches!(m.rank.as_str(), "Minion" | "MinionLv2"),
                    proxy: id == 8003060,
                })
            })
            .collect()
    }
    pub(super) fn targets(&self, e: &Encounter<'_>) -> Result<Value> {
        let mut targets = vec![];
        for (side, node) in e
            .floor
            .nodes
            .iter()
            .chain(e.extra.into_iter().flat_map(|x| &x.nodes))
            .enumerate()
        {
            for (wave, w) in node.waves.iter().enumerate() {
                for (target, m) in self.enemies(w)?.iter().enumerate() {
                    if m.id != 8003060 {
                        targets.push(json!({"side":side,"wave":wave,"target":target,"name":m.name,"hp":m.bars.iter().sum::<f64>() as u64}));
                    }
                }
            }
        }
        Ok(json!({"targets":targets}))
    }
    pub(super) fn spec(
        &self,
        e: &Encounter<'_>,
        stage: &Stage,
        q: &Value,
        side: usize,
        team: Vec<Unit>,
    ) -> Result<Job> {
        let node = e
            .floor
            .nodes
            .iter()
            .chain(e.extra.into_iter().flat_map(|f| &f.nodes))
            .nth(side)
            .ok_or(Unsupported)?;
        let single = stage.wire["scope"] == "single";
        let single_wave = if single {
            Some(index(q.get("wave"), node.waves.len())?)
        } else {
            None
        };
        let mut waves = vec![];
        for (i, w) in node.waves.iter().enumerate() {
            if single_wave.is_some_and(|j| i != j) {
                continue;
            }
            let mut group = self.enemies(w)?;
            if single {
                let k = index(q.get("target"), group.len())?;
                if group[k].proxy {
                    return Err(Invalid("虚构集合体不是可独立挑战的敌人"));
                }
                group = vec![group.swap_remove(k)];
            }
            let field = w
                .field
                .filter(|&x| x > 0)
                .unwrap_or(group.len())
                .min(group.len());
            if !(1..=5).contains(&field) {
                return Err(Unsupported);
            }
            let leader = if single || e.season.mode != Mode::Story {
                None
            } else if group[0].proxy {
                Some(0)
            } else if i > 0 && e.season.id.as_str() >= "2010" {
                (0..field)
                    .rev()
                    .filter(|&k| group[k].elite)
                    .max_by(|&a, &b| group[a].bars[0].total_cmp(&group[b].bars[0]))
            } else {
                None
            };
            let hp = group.iter().flat_map(|m| &m.bars).sum();
            use star_engine::EnemyScript;
            let mut reinforcement = None;
            if stage.model == 4 && !single && e.season.mode == Mode::Maze {
                let families = group
                    .iter()
                    .filter(|m| matches!(m.id, 4013010 | 4033030 | 3024030))
                    .map(|m| m.id)
                    .collect::<std::collections::BTreeSet<_>>();
                for m in &mut group {
                    m.script = match m.id {
                        5013010 => EnemyScript::Rocker,
                        4033030 if families.len() == 1 => EnemyScript::Griffin,
                        3024030 if families.len() == 1 => EnemyScript::Swarm,
                        4013010 if families.len() == 1 => EnemyScript::Vanguard,
                        4012010 => EnemyScript::Fighter,
                        5023020 => EnemyScript::Devourer,
                        _ => continue,
                    };
                    use star_engine::Element::{Ice, Imaginary, Physical, Quantum, Thunder};
                    let (id, name, elements, tough, hp_ratio, speed_ratio) = match m.script {
                        EnemyScript::Vanguard => (
                            4012010,
                            "天谴斗士",
                            vec![Thunder, Quantum, Imaginary],
                            30.,
                            241.8 / 1674.,
                            100. / 132.,
                        ),
                        EnemyScript::Griffin => (
                            4032050,
                            "黑潮朽弓",
                            vec![Physical, Ice, Quantum],
                            30.,
                            279. / 1395.,
                            0.,
                        ),
                        EnemyScript::Swarm => (
                            8022012,
                            "幼蛰虫",
                            vec![Quantum, Imaginary],
                            60.,
                            651. / 7440.,
                            132. / 144.,
                        ),
                        _ => continue,
                    };
                    reinforcement = Some(Box::new(Monster {
                        id,
                        name: name.into(),
                        script: m.script.summons().ok_or(Unsupported)?,
                        elements,
                        tough,
                        elite: false,
                        bars: vec![(m.bars[0] * hp_ratio).round_ties_even()],
                        speed: m.speed * speed_ratio,
                        resist: if m.script == EnemyScript::Swarm {
                            (m.resist - 0.1).max(0.)
                        } else {
                            m.resist
                        },
                        ..m.clone()
                    }));
                }
            }
            // In the maze the lance is the HP controller, not the target.
            // Compile the foreground incarnation and a separate summon template.
            let conquest = if stage.model == 4
                && !single
                && e.season.mode == Mode::Maze
                && group.len() == 1
                && group[0].id == 4014020
                && group[0].bars.len() == 2
            {
                use star_engine::Element::{Ice, Imaginary, Quantum, Thunder};
                let body = &mut group[0];
                body.id = 4014012;
                body.name = "蛮神，疯王，纷争的化身".into();
                body.elements = vec![Ice, Thunder, Quantum];
                body.tough = 720. / 3.;
                body.speed *= 120. / 60.;
                Some(Box::new(Monster {
                    id: 4012060,
                    name: "征服或被征服".into(),
                    elements: vec![Thunder, Quantum, Imaginary],
                    tough: 240. / 3.,
                    bars: vec![(body.bars[0] * 488.25 / 5580.).round_ties_even()],
                    speed: 0.,
                    elite: false,
                    resist: body.resist,
                    ..body.clone()
                }))
            } else {
                None
            };
            waves.push(star_engine::Wave {
                group,
                field,
                hp,
                leader,
                conquest,
                reinforcement,
            });
        }
        let name = q["blessings"][side.to_string()]
            .as_str()
            .unwrap_or_default();
        let field = FIELDS.iter().position(|&x| x == name).ok_or(Unsupported)?;
        let bonus = if field == 0 {
            vec![]
        } else {
            e.season
                .effects
                .iter()
                .find(|x| x.name == name)
                .filter(|x| x.params.len() >= [0, 2, 2, 2, 2, 1, 2, 3][field])
                .ok_or(Invalid("档案缺少增益参数"))?
                .params
                .clone()
        };
        Ok(Job {
            model: stage.model,
            side,
            sp: Job::opening_sp(&team),
            team,
            waves,
            seed: e.seed.wrapping_add(12345 + 19937 * side as u32),
            rounds: stage.rounds,
            maze: e.season.mode == Mode::Maze,
            boss: e.season.mode == Mode::Boss,
            single,
            zero: stage.wire["goal"] == "zero",
            clear: stage.wire["goal"] == "clear",
            turbulence: e.turbulence.into(),
            stack_field: e.season.id == "1037",
            boss_field: e.season.id == "3023",
            field,
            bonus,
            story_event: stage.model >= 2 && e.season.id == "2028",
        })
    }
}
pub(super) const FIELDS: [&str; 8] = [
    "",
    "气涌如山",
    "膏腴之地",
    "牵丝攀藤",
    "博弈战场",
    "才藻富赡",
    "披坚执锐",
    "狂想",
];
fn index(x: Option<&Value>, len: usize) -> Result<usize> {
    Ok(integer(x, 0, 0, len.checked_sub(1).ok_or(Unsupported)? as u32)? as usize)
}
pub(super) struct Stage {
    pub wire: Value,
    pub model: u32,
    pub sides: Vec<usize>,
    pub rounds: usize,
    pub target: u32,
    pub rule: String,
}
impl Encounter<'_> {
    pub(super) fn stage(&self, q: &Value, model: u32) -> Result<Stage> {
        let s = self.season;
        let l = self.floor;
        let scope = text(q, "scope", "both")?;
        let goal = text(q, "goal", "clear")?;
        let star = matches!(scope, "triple" | "third") || (scope == "single" && q["side"] == 2);
        let rules = if star {
            self.extra.ok_or(Invalid("该分期与层数没有星启节点 3"))?
        } else {
            l
        };
        let maze = s.mode == Mode::Maze;
        match goal {
            "bonus" if scope != "triple" => return Err(Invalid("额外目标仅适用于星启三队整关")),
            "stars" if scope == "single" => return Err(Invalid("单怪不能判定整关星数")),
            "zero" if maze => (),
            "clear" | "stars" | "bonus" => (),
            _ => return Err(Invalid("目标不适用于当前模式")),
        }
        let total = 2 + usize::from(star);
        let sides = match scope {
            "both" => vec![0, 1],
            "triple" => vec![0, 1, 2],
            "upper" => vec![0],
            "lower" => vec![1],
            "third" => vec![2],
            "single" => vec![index(q.get("side"), total)?],
            _ => return Err(Invalid("未知节点范围")),
        };
        let rounds = rules.rounds.filter(|&x| x != 0).unwrap_or(30);
        let mut thresholds = vec![];
        let mut bonus = None;
        let (a, b) = if maze {
            ("剩余", '轮')
        } else {
            ("获得", '分')
        };
        for text in &rules.goals {
            if let Some(v) = text
                .split_once(a)
                .and_then(|x| x.1.split_once(b))
                .and_then(|x| x.0.parse::<u32>().ok())
            {
                if text.starts_with("额外：") {
                    bonus = Some(v)
                } else {
                    thresholds.push(v)
                }
            }
        }
        let err = || Invalid("关卡目标无法识别，未使用猜测门槛");
        let high = *thresholds.iter().max().ok_or_else(err)?;
        let limit = if maze {
            rounds.checked_sub(high).ok_or_else(err)?
        } else {
            0
        };
        let (target, rule) = if maze {
            let n = match goal {
                "zero" => 0,
                "stars" => limit,
                "bonus" => rounds.checked_sub(bonus.ok_or_else(err)?).ok_or_else(err)?,
                _ => rounds - 1,
            };
            (
                n,
                format!(
                    "击败全部目标 · 合计 ≤ {n} 轮{}",
                    if goal == "clear" { "" } else { " · 无减员" }
                ),
            )
        } else if scope == "single" {
            (0, "在时限内击败指定目标（不计整关）".into())
        } else {
            let threshold = match goal {
                "bonus" => bonus.ok_or_else(err)?,
                "stars" => high,
                _ => *thresholds.iter().min().unwrap(),
            };
            let target = (threshold as usize * sides.len() / total) as u32;
            let mut value = target.to_string();
            let mut i = value.len();
            while i > 3 {
                i -= 3;
                value.insert(i, ',');
            }
            let suffix = if sides.len() == 1 {
                format!("（单节点 1/{total} 基准）")
            } else {
                String::new()
            };
            (target, format!("估算 ≥ {value} 分{suffix}"))
        };
        let wire = json!({"model":model,"period":s.id,"mode":s.mode,"name":s.name,"floor":l.number,"scope":scope,"goal":goal,"rounds":rounds,"limit":limit,"thresholds":thresholds,"bonus":bonus,"star":star,"hasThird":self.extra.is_some(),"totalNodes":total,"env":l.env,"seed":self.seed,"turbulence":self.turbulence});
        Ok(Stage {
            wire,
            model,
            sides,
            rounds: rounds as usize,
            target,
            rule,
        })
    }
}
