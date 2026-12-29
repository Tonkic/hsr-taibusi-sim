//! A manual, data-only import. Skill descriptions are display strings, never rules.
use super::*;
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
const BAD: Error = Invalid("终局档案字段或引用无效");
const MODES: [(&str, &str); 3] = [
    ("maze", "maze"),
    ("story", "maze_extra"),
    ("boss", "maze_boss"),
];
fn num(v: &Value) -> Result<f64> {
    v.as_f64().filter(|x| x.is_finite()).ok_or(BAD)
}
fn zero(v: &Value) -> Result<f64> {
    if v.is_null() {
        Ok(0.)
    } else {
        num(v)
    }
}
fn matches_id(v: &Value, key: &str) -> bool {
    v == key || !key.starts_with('0') && v.as_u64().is_some_and(|n| key.parse::<u64>() == Ok(n))
}
fn id(v: &Value) -> Result<u64> {
    v.as_u64().ok_or(BAD)
}
fn array(v: &Value) -> Result<&[Value]> {
    if v.is_null() {
        Ok(&[])
    } else {
        list(v)
    }
}
fn date(s: &str) -> Result<NaiveDateTime> {
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(d.and_hms_opt(0, 0, 0).unwrap());
    }
    NaiveDateTime::parse_from_str(&s.replace('T', " "), "%Y-%m-%d %H:%M:%S%.f").map_err(|_| BAD)
}
fn dates(mode: &str, k: &str, m: &Value, now: NaiveDateTime) -> Result<Option<Value>> {
    let maze = mode == "maze";
    if maze && matches!(k, "100" | "900") {
        return Ok(None);
    }
    let mut start = m["live_begin"].as_str().unwrap_or_default();
    let mut end = m["live_end"].as_str().unwrap_or_default();
    let mut note = "";
    if maze && start.is_empty() && end.is_empty() {
        (start, end) = match k {
            "1014" => ("2024-05-13", "2024-06-24"),
            "1034" => ("2026-08-17", ""),
            "1035" => ("", "2026-11-02"),
            _ => return Ok(None),
        };
        note = "日期参考星铁档案馆，缺失端点未推算。";
    } else if start.is_empty() || end.is_empty() {
        return Ok(None);
    }
    if maze && k == "117" {
        note = "首期起点为配置时间，早于公测，不代表实际可玩日期。";
    }
    if mode == "boss"
        && k == "3023"
        && end.starts_with("2027-01-28")
        && text(&m["end"])?.starts_with("2027-02-08")
    {
        end = text(&m["end"])?;
        note =
            "索引 live_end 为 2027-01-28，关卡详情和星铁档案馆均为 2027-02-08；此处采用详情日期。";
    }
    let first = date(if start.is_empty() { end } else { start })?;
    if !start.is_empty() && !end.is_empty() && first >= date(end)? {
        return Err(Invalid("关卡时间范围无效"));
    }
    Ok((first <= now).then(|| json!({"start":start,"end":end,"note":note})))
}
fn significant(n: f64) -> String {
    let exp = format!("{n:.7e}");
    let (s, e) = exp.split_once('e').unwrap();
    let e = e.parse::<i32>().unwrap();
    if !(-4..8).contains(&e) {
        return format!("{}e{e:+03}", s.trim_end_matches('0').trim_end_matches('.'));
    }
    let s = format!("{:.*}", (7 - e) as usize, n);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}
fn render(v: &Value, params: &[Value]) -> Result<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("<[^>]+>").unwrap());
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"#([0-9]+)(?:\[[a-zA-Z0-9.]+\])?(%?)").unwrap());
    let s = TAG
        .replace_all(v.as_str().unwrap_or_default(), "")
        .replace("\\n", "\n");
    let s = s.trim();
    let mut out = String::new();
    let mut start = 0;
    for m in TOKEN.captures_iter(s) {
        let hit = m.get(0).unwrap();
        out.push_str(&s[start..hit.start()]);
        start = hit.end();
        if let Some(x) = m[1]
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| params.get(n))
            .filter(|x| !x.is_null())
        {
            let n = num(x)? * if &m[2] == "%" { 100. } else { 1. };
            if !n.is_finite() {
                return Err(BAD);
            }
            out.push_str(&significant(n));
            out.push_str(&m[2]);
        } else {
            out.push_str(hit.as_str());
        }
    }
    out.push_str(&s[start..]);
    Ok(out)
}
fn effect(v: &Value) -> Result<Value> {
    if v.is_string() {
        return Ok(json!({"name":"","desc":render(v,&[])?}));
    }
    let mut p = array(&v["param_fix"])?;
    if p.is_empty() {
        p = array(&v["param"])?;
    }
    Ok(
        json!({"name":render(&v["name"],&[])?,"desc":render(&v["desc"],p)?,"answer":render(&v["answer"],p)?,"params":p}),
    )
}
fn goal(v: &Value) -> Result<String> {
    if zero(&v["param"])? == 0. && text(&v["name"])?.contains("无法战斗角色不超过") {
        Ok("无队员倒下".into())
    } else {
        render(&v["name"], std::slice::from_ref(&v["param"]))
    }
}
const STATS: [&str; 5] = ["HP", "Speed", "Stance", "Attack", "Defence"];
struct Monster {
    meta: Value,
    base: [f64; 5],
    add: f64,
    res: f64,
}
impl Monster {
    fn stats(&self, h: &Value, e: &Value, bonus: f64) -> Result<Value> {
        let mut a = self.base;
        for (i, k) in STATS.iter().enumerate() {
            let ratio = format!("{k}Ratio");
            a[i] *= num(&h[&ratio])?;
            a[i] *= num(&e[&ratio])?;
        }
        let hp = (a[0] * (1. + bonus) + 0.5).floor();
        if !(1.0..=9e15).contains(&hp) {
            return Err(BAD);
        }
        let round = |n: f64| -> Result<f64> {
            if !n.is_finite() {
                return Err(BAD);
            }
            format!("{n:.2}").parse().map_err(|_| BAD)
        };
        let stat = |i: usize, v: f64| -> Result<Option<f64>> {
            (self.base[i] != 0.).then(|| round(v)).transpose()
        };
        Ok(json!([
            hp as u64,
            stat(1, a[1] + self.add)?,
            stat(2, a[2] / 3.)?,
            round((self.res + zero(&h["StatusResistance"])?) * 100.)?,
            stat(3, a[3])?,
            stat(4, a[4])?
        ]))
    }
}
struct Tables<'a> {
    monsters: BTreeMap<u64, Monster>,
    hard: BTreeMap<(u64, u64), &'a Value>,
    elite: BTreeMap<u64, &'a Value>,
    used: BTreeSet<u64>,
}
impl<'a> Tables<'a> {
    fn new(t: &'a Value) -> Result<Self> {
        let mut monsters = BTreeMap::new();
        let mut hard = BTreeMap::new();
        let mut elite = BTreeMap::new();
        for (k, row) in object(&t["monstervalue"])? {
            let name = &t["monster"][k];
            if k.is_empty()
                || !k.bytes().all(|b| b.is_ascii_digit())
                || text(&name["zh"])?.is_empty()
            {
                return Err(BAD);
            }
            let phases = array(&row["PhaseList"])?
                .iter()
                .map(|v| &v["phase_max_hp_ratio"])
                .collect::<Vec<_>>();
            for c in list(&row["child"])? {
                let mut base = [0.; 5];
                for (i, key) in STATS.iter().enumerate() {
                    base[i] =
                        zero(&row[format!("{key}Base")])? * num(&c[format!("{key}ModifyRatio")])?;
                }
                let meta = json!({"base":k,"name":name["zh"],"rank":row["Rank"],"weak":array(&c["StanceWeakList"])?,"icon":name["icon"],"phases":phases});
                if monsters
                    .insert(
                        id(&c["Id"])?,
                        Monster {
                            meta,
                            base,
                            add: zero(&c["SpeedModifyValue"])?,
                            res: zero(&row["StatusResistanceBase"])?,
                        },
                    )
                    .is_some()
                {
                    return Err(BAD);
                }
            }
        }
        for h in list(&t["HardLevelGroup"])? {
            hard.insert((id(&h["HardLevelGroup"])?, id(&h["Level"])?), h);
        }
        for e in list(&t["EliteGroup"])? {
            elite.insert(id(&e["EliteGroup"])?, e);
        }
        Ok(Self {
            monsters,
            hard,
            elite,
            used: BTreeSet::new(),
        })
    }
    fn node(&mut self, row: &Value, s: &str, mode: &str) -> Result<Value> {
        let get = |k: &str| &row[format!("{k}{s}")];
        let events = list(get("event_id_list"))?;
        if events.is_empty() {
            return Err(BAD);
        }
        let boss = get("boss_monster_id");
        if !boss.is_null() && boss != 0 {
            self.used.insert(id(boss)?);
        }
        let mut result = json!({"elements":array(get("damage_type"))?,"boss":boss});
        let mut waves = vec![];
        if mode == "boss" {
            let mut mechanics = vec![];
            let cfg = get("boss_monster_config");
            for key in ["tag_list", "phase_list", "text_guide_list"] {
                for v in array(&cfg[key])? {
                    mechanics.push(effect(v)?);
                }
            }
            result["mechanics"] = Value::Array(mechanics);
            result["skills"] = json!(array(&row[format!("boss_monster_id{s}_skill_list")])?);
        }
        for (n, event) in events.iter().enumerate() {
            let level = id(&event["level"])?;
            let group = id(&event["hard_level_group"])?;
            let hard = self.hard.get(&(group, level)).ok_or(BAD)?;
            let mut groups = vec![];
            for g in list(&event["monster_list"])? {
                groups.push(object(g)?.values().map(id).collect::<Result<Vec<_>>>()?);
            }
            let pools = if mode == "story" {
                if events.len() != 1 {
                    return Err(BAD);
                }
                self.used.extend(groups.iter().flatten().copied());
                result["stageRefs"] = json!(groups);
                let mut pools = object(get("infinite_list"))?
                    .values()
                    .cloned()
                    .collect::<Vec<_>>();
                pools.sort_by_key(|v| v["infinite_wave_id"].as_u64());
                pools
            } else {
                groups.into_iter().map(|ids|json!({"monster_group_id_list":ids,"elite_group":event.get("elite_group").unwrap_or(&json!(1))})).collect()
            };
            if pools.is_empty() {
                return Err(BAD);
            }
            for (i, w) in pools.iter().enumerate() {
                let ids = list(&w["monster_group_id_list"])?;
                if ids.is_empty() {
                    return Err(BAD);
                }
                let params = array(&w["param_list"])?;
                if w["ability"].as_str().is_some_and(|x| !x.is_empty())
                    && (w["ability"] != "FantasticStory_Wave_Ability_0001" || params.len() != 2)
                {
                    return Err(Invalid("未知补位池倍率"));
                }
                let bonus = if params.is_empty() {
                    0.
                } else {
                    num(params.get(1).ok_or(BAD)?)?
                };
                let elite = self.elite.get(&id(&w["elite_group"])?).ok_or(BAD)?;
                let mut stats = json!({});
                for v in ids {
                    let mid = id(v)?;
                    if self.used.len() > 100000 {
                        return Err(BAD);
                    }
                    self.used.insert(mid);
                    stats[mid.to_string()] = self
                        .monsters
                        .get(&mid)
                        .ok_or(BAD)?
                        .stats(hard, elite, bonus)?;
                }
                waves.push(json!({"stage":event["stage_id"],"battle":n+1,"wave":i+1,"level":level,"ids":ids,"cap":w["max_monster_count"],"field":w["max_teammate_count"],"params":params,"stats":stats,"group":w["elite_group"],"hard":group}));
            }
        }
        result["waves"] = Value::Array(waves);
        Ok(result)
    }
    fn season(
        &mut self,
        mode: &str,
        key: &str,
        m: &Value,
        mut season: Value,
        d: &Value,
    ) -> Result<Value> {
        let maze = mode == "maze";
        let rows = list(if maze { d } else { &d["level"] })?;
        if rows.is_empty() || (!maze && !matches_id(&d["id"], key)) {
            return Err(BAD);
        }
        let mut effects = vec![];
        if !maze {
            for (label, k) in [
                ("环境", "buff"),
                ("赛季效果", "sub_option"),
                ("可选增益", "option"),
                ("节点 1", "buff_list1"),
                ("节点 2", "buff_list2"),
                ("节点 3", "buff_list3"),
            ] {
                let rows = d[k]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| std::slice::from_ref(&d[k]));
                for v in rows {
                    if ["name", "desc"]
                        .iter()
                        .any(|k| v[*k].as_str().is_some_and(|x| !x.is_empty()))
                    {
                        let mut e = effect(v)?;
                        e["group"] = label.into();
                        effects.push(e);
                    }
                }
            }
        }
        let mut levels: Vec<Value> = vec![];
        for r in rows {
            let extra = r.get("event_id_list").is_some();
            let mut nodes = vec![];
            let (number, env) = if extra {
                let prev = levels
                    .last()
                    .filter(|l| l["id"] == r["pre_id"])
                    .ok_or(BAD)?;
                nodes.push(self.node(r, "", mode)?);
                (prev["number"].clone(), prev["env"].clone())
            } else {
                for s in ["1", "2"] {
                    nodes.push(self.node(r, s, mode)?);
                }
                (
                    json!(levels.len() + 1),
                    render(&r["desc"], array(&r["param"])?)?.into(),
                )
            };
            let mut goals = list(&r["challenge"])?
                .iter()
                .map(goal)
                .collect::<Result<Vec<_>>>()?;
            if r["challenge_special"].get("name").is_some() {
                goals.push(format!("额外：{}", goal(&r["challenge_special"])?));
            }
            levels.push(json!({"id":id(&r["id"])?,"number":number,"extra":extra,"name":render(&r["name"],&[])?,"goals":goals,"rounds":if maze{&r["countdown"]}else{&Value::Null},"env":env,"nodes":nodes}));
        }
        object(&season)?;
        season["id"] = key.into();
        season["mode"] = mode.into();
        season["name"] = text(&m["zh"])?.into();
        season["levels"] = Value::Array(levels);
        season["effects"] = Value::Array(effects);
        Ok(season)
    }
}
fn floors(v: &Value) -> Result<BTreeSet<(String, String, u64)>> {
    let mut keys = BTreeSet::new();
    for season in list(&v["seasons"])? {
        for level in list(&season["levels"])? {
            if !keys.insert((
                text(&season["mode"])?.into(),
                text(&season["id"])?.into(),
                id(&level["id"])?,
            )) {
                return Err(BAD);
            }
        }
    }
    Ok(keys)
}
fn publish(root: &Path, v: &Value) -> Result<Value> {
    let folder = root.join("endgame");
    let path = folder.join("endgame.json");
    let levels = floors(v)?;
    let mut raw = encode(v);
    raw.pop();
    if raw.len() > MAX as usize {
        return Err(BAD);
    }
    let archive: star_domain::archive::Archive = serde_json::from_slice(&raw)?;
    if archive.seasons.is_empty() || archive.monsters.is_empty() {
        return Err(BAD);
    }
    if path.try_exists()? {
        let prev = read(&path, MAX)?;
        if !floors(&serde_json::from_slice(&prev)?)?.is_subset(&levels) {
            return Err(Invalid("来源移除了历史关卡，已保留旧档案"));
        }
        let backup = folder.join(format!("{}.json", digest(&prev)));
        if !backup.try_exists()? {
            write(&backup, &prev, false)?;
        } else if read(&backup, MAX)? != prev {
            return Err(Invalid("历史档案校验失败"));
        }
    }
    write(&path, &raw, true)?;
    Ok(
        json!({"version":archive.version,"seasons":archive.seasons.len(),"levels":levels.len(),"monsters":archive.monsters.len(),"sha256":digest(&raw)}),
    )
}
pub(super) fn sync(root: &Path, get: &dyn Fetch) -> Result<Value> {
    let version = sources::versions(get)?["live"].clone();
    let rev = text(&version)?;
    let now = DateTime::<Utc>::from(std::time::SystemTime::now())
        .with_timezone(&FixedOffset::east_opt(28800).unwrap());
    let mut inputs = json!({});
    let mut budget = 256 * 1024 * 1024usize;
    let mut fetch = |k: &str| -> Result<Value> {
        let raw = get.get(
            &format!("https://static.nanoka.cc/hsr/{rev}/{k}.json"),
            16 * 1024 * 1024,
        )?;
        budget = budget.checked_sub(raw.len()).ok_or(BAD)?;
        inputs[k] = digest(&raw).into();
        Ok(serde_json::from_slice(&raw)?)
    };
    let mut t = json!({});
    for k in ["monster", "monstervalue", "HardLevelGroup", "EliteGroup"] {
        t[k] = fetch(k)?;
    }
    let mut tables = Tables::new(&t)?;
    let mut seasons = vec![];
    for (mode, key) in MODES {
        let index = fetch(key)?;
        let before = seasons.len();
        for (k, m) in object(&index)? {
            if !(3..=6).contains(&k.len())
                || !k.bytes().all(|b| b.is_ascii_digit())
                || !matches_id(&m["id"], k)
            {
                return Err(BAD);
            }
            if let Some(range) = dates(mode, k, m, now.naive_local())? {
                if seasons.len() >= 512 {
                    return Err(BAD);
                }
                let d = fetch(&format!("zh/{mode}/{k}"))?;
                seasons.push(tables.season(mode, k, m, range, &d)?);
            }
        }
        if before == seasons.len() {
            return Err(Invalid("三模式数据不齐全"));
        }
    }
    let mut monsters = json!({});
    for key in tables.used {
        monsters[key.to_string()] = tables.monsters.remove(&key).ok_or(BAD)?.meta;
    }
    get.checkpoint()?;
    publish(
        root,
        &json!({"version":version,"updated":now.to_rfc3339(),"inputs":inputs,"monsters":monsters,"seasons":seasons}),
    )
}

#[test]
fn archive_windows() {
    let now = date("2026-12-28 04:00:00").unwrap();
    let m = json!({"live_begin":"2026-12-28 04:00:00","live_end":"2027-01-28 04:00:00","end":"2027-02-08 04:00:00"});
    assert_eq!(
        dates("boss", "3023", &m, now).unwrap().unwrap()["end"],
        m["end"]
    );
    assert!(dates("boss", "3023", &m, now - chrono::Duration::hours(1))
        .unwrap()
        .is_none());
    assert!(dates("maze", "100", &m, now).unwrap().is_none());
    assert_eq!(
        dates("maze", "1034", &json!({}), now).unwrap().unwrap()["end"],
        ""
    );
    assert_eq!(
        render(
            &json!("<unbreak>#1[i]%</unbreak> · #2[i]"),
            &[json!(0.25), json!(5)]
        )
        .unwrap(),
        "25% · 5"
    );
}
#[test]
fn three_modes_and_history() {
    struct Source(bool);
    impl Fetch for Source {
        fn get(&self, url: &str, _: u64) -> Result<Vec<u8>> {
            let key = url
                .strip_suffix(".json")
                .unwrap()
                .rsplit('/')
                .next()
                .unwrap();
            let data = match key {
                "manifest" => json!({"hsr":{"live":"4.8","latest":"4.8","available":["4.8"]}}),
                "monster" => json!({"1":{"zh":"目标"}}),
                "monstervalue" => {
                    json!({"1":{"Rank":"Minion","HPBase":232.5,"SpeedBase":100,"StanceBase":90,"AttackBase":18,"DefenceBase":210,"StatusResistanceBase":0.1,"child":[{"Id":2,"HPModifyRatio":1,"SpeedModifyRatio":1,"StanceModifyRatio":1,"AttackModifyRatio":1,"DefenceModifyRatio":1}]}})
                }
                "HardLevelGroup" => {
                    json!([{"HardLevelGroup":1,"Level":85,"HPRatio":188.263594,"SpeedRatio":1.2,"StanceRatio":1,"AttackRatio":1,"DefenceRatio":1,"StatusResistance":0.1}])
                }
                "EliteGroup" => {
                    json!([{"EliteGroup":1,"HPRatio":1,"SpeedRatio":1,"StanceRatio":1,"AttackRatio":1,"DefenceRatio":1}])
                }
                "maze" | "maze_extra" | "maze_boss" => {
                    json!({"101":{"id":101,"zh":"示例","live_begin":"2020-01-01","live_end":"2021-01-01"}})
                }
                "101" => {
                    let event = json!([{"level":85,"hard_level_group":1,"stage_id":101,"monster_list":[{"monster0":2}]}]);
                    let pool = json!({"1011":{"infinite_wave_id":1011,"monster_group_id_list":[2,2],"elite_group":1,"max_monster_count":2,"max_teammate_count":1,"ability":"FantasticStory_Wave_Ability_0001","param_list":[0,4]}});
                    let level = json!([{"id":if self.0{9}else{8},"event_id_list1":event,"event_id_list2":event,"infinite_list1":pool,"infinite_list2":pool,"challenge":[]}]);
                    if url.contains("/zh/maze/") {
                        level
                    } else {
                        json!({"id":101,"level":level})
                    }
                }
                _ => return Err(Error::Network),
            };
            Ok(encode(&data))
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let path = root.join("endgame/endgame.json");
    let report = sync(root, &Source(false)).unwrap();
    assert_eq!(report["levels"], 3);
    let raw = fs::read(&path).unwrap();
    let v: Value = serde_json::from_slice(&raw).unwrap();
    let side = &v["seasons"][1]["levels"][0]["nodes"][0];
    assert_eq!(side["stageRefs"], json!([[2]]));
    assert_eq!(side["waves"][0]["ids"], json!([2, 2]));
    assert_eq!(
        side["waves"][0]["stats"]["2"],
        json!([218856, 120.0, 30.0, 20.0, 18.0, 210.0])
    );
    assert!(sync(root, &Source(true)).is_err());
    assert_eq!(fs::read(&path).unwrap(), raw);
    sync(root, &Source(false)).unwrap();
    assert_eq!(
        fs::read(root.join(format!("endgame/{}.json", digest(&raw)))).unwrap(),
        raw
    );
}
