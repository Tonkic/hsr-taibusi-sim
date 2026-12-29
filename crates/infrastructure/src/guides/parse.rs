use super::*;
use std::collections::BTreeMap;

pub(super) fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.trim_matches('\r').to_owned();
    }
    match v["tag"].as_str() {
        Some("br") => "\n".into(),
        Some("img" | "a" | "script" | "style") => String::new(),
        _ => children(v).iter().map(text).collect(),
    }
}
pub(super) fn children(v: &Value) -> &[Value] {
    v["children"].as_array().map_or(&[], Vec::as_slice)
}
fn canonical(s: &str) -> String {
    match s {
        "小黑塔" => "黑塔".into(),
        "三月七（存护）" | "三月七（巡猎）" => "三月七".into(),
        _ => s.replace(['·', '•', '★', '.'], ""),
    }
}
pub(super) struct Names<'a> {
    characters: BTreeMap<(String, &'a str, &'a str), Vec<&'a str>>,
    cones: BTreeMap<(&'a str, &'a str), &'a str>,
    sets: BTreeMap<&'a str, &'a str>,
}
impl<'a> Names<'a> {
    pub fn new(cat: &'a Value) -> Result<Self> {
        let mut v = Self {
            characters: BTreeMap::new(),
            cones: BTreeMap::new(),
            sets: BTreeMap::new(),
        };
        for (id, c) in cat["characters"].as_object().ok_or(BAD)? {
            v.characters
                .entry((
                    canonical(string(c, "name")?),
                    string(c, "path")?,
                    string(c, "element")?,
                ))
                .or_default()
                .push(id);
        }
        for (id, c) in cat["cones"].as_object().ok_or(BAD)? {
            if v.cones
                .insert((string(c, "name")?, string(c, "path")?), id)
                .is_some()
            {
                return Err(BAD);
            }
        }
        for (id, c) in cat["sets"].as_object().ok_or(BAD)? {
            if v.sets.insert(string(c, "name")?, id).is_some() {
                return Err(BAD);
            }
        }
        Ok(v)
    }
    pub fn character(&self, c: &Value) -> Result<(&[&str], &'static str)> {
        let path = match string(c, "path")? {
            "毁灭" => "Warrior",
            "巡猎" => "Rogue",
            "智识" => "Mage",
            "同谐" => "Shaman",
            "虚无" => "Warlock",
            "存护" => "Knight",
            "丰饶" => "Priest",
            "记忆" => "Memory",
            "欢愉" => "Elation",
            _ => return Err(BAD),
        };
        let element = match string(c, "element")? {
            "风" => "Wind",
            "物理" => "Physical",
            "火" => "Fire",
            "冰" => "Ice",
            "雷" => "Thunder",
            "虚数" => "Imaginary",
            "量子" => "Quantum",
            _ => return Err(BAD),
        };
        let name = string(c, "name")?;
        let player = name.strip_prefix("开拓者·") == c["path"].as_str();
        let ids = self
            .characters
            .get(&(
                if player {
                    "{NICKNAME}".into()
                } else {
                    canonical(name)
                },
                path,
                element,
            ))
            .ok_or("攻略角色、命途或属性与快照不匹配")?;
        if ids.len() != if player { 2 } else { 1 } {
            return Err(BAD);
        }
        Ok((ids, path))
    }
    pub fn set(&self, name: &str, inner: bool) -> Result<&str> {
        let id = *self.sets.get(name.trim()).ok_or("攻略套装与目录不匹配")?;
        if id.starts_with('3') != inner {
            return Err(BAD);
        }
        Ok(id)
    }
    fn sets(&self, s: &str, inner: bool) -> Result<Vec<Vec<&str>>> {
        s.trim()
            .trim_matches(['(', ')'])
            .split('>')
            .map(|tier| tier.split('/').map(|n| self.set(n, inner)).collect())
            .collect()
    }
    pub fn build(&self, b: &Value, path: &str) -> Result<Value> {
        let mut gear = vec![];
        let mut notes = vec![];
        let nodes = list(b, "content")?;
        let mut mains = json!({});
        let mut panel = vec![];
        let mut cones = vec![];
        let mut sub = String::new();
        let mut title = String::new();
        for t in nodes {
            let line = text(t);
            if t["tag"] == "h4" {
                title = line;
                continue;
            }
            match t["classes"].as_str().unwrap_or("") {
                "main-stat-list" => {
                    for row in children(t) {
                        let raw = text(row);
                        let (k, v) = raw.split_once('：').ok_or(BAD)?;
                        let slot = slot(k)?;
                        let tiers: Vec<Vec<_>> = v
                            .split('>')
                            .map(|tier| tier.split('/').map(stat).collect::<Result<_>>())
                            .collect::<Result<_>>()?;
                        mains[slot] = json!(tiers);
                    }
                }
                "panel-stat-list" => {
                    for row in children(t) {
                        let (first, rest) = children(row).split_first().ok_or(BAD)?;
                        let (key, n) =
                            first.as_str().and_then(|v| v.split_once('：')).ok_or(BAD)?;
                        let value = n
                            .trim()
                            .trim_end_matches('+')
                            .parse::<f64>()
                            .map_err(|_| BAD)?;
                        let condition = rest.iter().map(text).collect::<String>();
                        panel.push(json!({"stat":key,"value":value,"plus":n.trim().ends_with('+'),"condition":condition,"unit":match key{"暴击率"|"暴击伤害"|"击破特攻"|"效果命中"=>"%",_=>"points"}}));
                    }
                }
                "cone-priority-order" => {
                    for name in line.split('>') {
                        let name = name.trim();
                        let (name, rank) = match name.strip_suffix("|叠影5") {
                            Some(n) => (n, Some(5)),
                            None => (name, None),
                        };
                        let id = self
                            .cones
                            .get(&(name.trim(), path))
                            .ok_or("攻略光锥与命途不匹配")?;
                        cones.push(json!({"id":id,"rank":rank}));
                    }
                }
                _ if t["tag"] == "p" && title == "副词条相对收益" => sub = line,
                _ if t["tag"] == "p" => {
                    let mut outer = vec![];
                    let mut inner = vec![];
                    let mut conditions = vec![];
                    for row in line.lines() {
                        match row.split_once('：') {
                            Some(("外圈 4", s)) => outer.push(self.sets(s, false)?),
                            Some(("外圈 2+2", s)) => {
                                let (a, b) = s.split_once('+').ok_or(BAD)?;
                                outer.push(self.sets(a, false)?);
                                outer.push(self.sets(b, false)?);
                            }
                            Some(("内圈" | "内圈（任选其一）", s)) => {
                                inner = self.sets(s, true)?
                            }
                            _ if !row.trim().is_empty() => conditions.push(row.trim().to_owned()),
                            _ => (),
                        }
                    }
                    if outer.is_empty() && inner.is_empty() {
                        notes.extend(conditions)
                    } else {
                        if outer.len() > 2 {
                            return Err(BAD);
                        }
                        gear.push(json!({"outer":outer,"inner":inner,"conditions":conditions}));
                    }
                }
                _ => (),
            }
        }
        if mains.as_object().is_none_or(|v| v.len() != 4) || gear.is_empty() {
            return Err(BAD);
        }
        Ok(
            json!({"name":string(b,"name")?.trim(),"version":b["version"],"gear":gear,"mains":mains,"substats":subtiers(&sub)?,"subText":sub,"panel":panel,"cones":cones,"notes":notes}),
        )
    }
}
pub(super) fn slot(s: &str) -> Result<&'static str> {
    Ok(match s.trim_end_matches('：') {
        "躯干" => "BODY",
        "脚部" => "FOOT",
        "位面球" => "NECK",
        "连结绳" => "OBJECT",
        _ => return Err(BAD),
    })
}
pub(super) fn stat(s: &str) -> Result<&'static str> {
    Ok(match s.trim() {
        "暴击" | "暴击率" | "满暴击率" => "CriticalChanceBase",
        "暴伤" | "爆伤" | "暴击伤害" => "CriticalDamageBase",
        "攻击力" | "大攻击" | "攻击" => "AttackAddedRatio",
        "防御力" | "大防御" => "DefenceAddedRatio",
        "大生命" | "生命值" | "生命" => "HPAddedRatio",
        "速度" => "SpeedDelta",
        "击破特攻" => "BreakDamageAddedRatioBase",
        "效果抵抗" => "StatusResistanceBase",
        "效果命中" => "StatusProbabilityBase",
        "充能效率" => "SPRatioBase",
        "治疗量提高" => "HealRatioBase",
        "物理球" => "PhysicalAddedRatio",
        "风球" => "WindAddedRatio",
        "火球" => "FireAddedRatio",
        "冰球" => "IceAddedRatio",
        "雷球" => "ThunderAddedRatio",
        "量子球" => "QuantumAddedRatio",
        "虚数球" => "ImaginaryAddedRatio",
        "其他" => "*",
        _ => return Err("无法识别攻略词条"),
    })
}
fn subtiers(s: &str) -> Result<Vec<Vec<Value>>> {
    let s = s.trim().trim_start_matches("图鉴副词条优先级：");
    if s.is_empty() {
        return Ok(vec![]);
    }
    s.split('>')
        .map(|tier| {
            tier.split('/')
                .map(|x| {
                    let x = x
                        .trim()
                        .split(['，', '（'])
                        .next()
                        .ok_or(BAD)?
                        .trim_start_matches(['只', '堆', '优', '先']);
                    let pos = x.find(|ch: char| ch.is_ascii_digit()).unwrap_or(x.len());
                    let key = stat(&x[..pos])?;
                    // A hit-rate threshold is not a relative gain.
                    let gain = if pos == x.len() || key == "StatusProbabilityBase" {
                        None
                    } else {
                        Some(
                            x[pos..]
                                .trim_end_matches('%')
                                .parse::<f64>()
                                .map_err(|_| BAD)?,
                        )
                    };
                    Ok(json!({"stat":key,"gain":gain}))
                })
                .collect()
        })
        .collect()
}
