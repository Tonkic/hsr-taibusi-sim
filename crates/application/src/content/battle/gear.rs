use super::*;
use crate::equipment::build::Build;
pub(crate) struct Worn<'a> {
    pub build: Build,
    pub spec: Value,
    pub t: &'a EquipmentTables,
    pub copies: bool,
}
pub(super) fn new_card(id: u32) -> Option<usize> {
    Some(match id {
        20023 => 1,
        20024 | 21066 | 22009 => 2,
        21064 | 21065 | 22007 | 23024 => 3,
        23008 | 23057 | 23063 | 23065 | 23067 => 4,
        23055 | 23059 => 5,
        23054 | 23062 => 6,
        23053 | 23058 => 7,
        _ => return None,
    })
}
pub(super) fn card_rule(p: &Panel, model: u32) -> Result<u32, Invalid> {
    if model == 1 || !p.matched {
        return Ok(0);
    }
    let id = p.cone_id.parse().map_err(|_| Invalid::Cone)?;
    let Some(min) = card_min(id).or_else(|| if model == 4 { new_card(id) } else { None }) else {
        return Ok(0);
    };
    if p.cone_params.len() < min {
        return Err(Invalid::Cone);
    }
    Ok(id)
}
fn card_min(id: u32) -> Option<usize> {
    Some(match id {
        20001 | 20002 | 20005 | 20006 | 20008 | 20011 | 20012 | 20013 | 20015 | 20017 | 21005
        | 21011 | 21018 | 21029 => 1,
        20000 | 20004 | 20007 | 20009 | 20014 | 20016 | 21000 | 21001 | 21003 | 21004 | 21007
        | 21008 | 21010 | 21012 | 21013 | 21017 | 21021 | 21022 | 21025 | 21026 | 21028 | 21033
        | 21034 | 22000 => 2,
        21006 | 21014 | 21015 | 21019 | 21020 | 21027 | 21032 | 21035 | 23002 | 23003 | 23010
        | 23013 => 3,
        24000 => 4,
        23001 | 23006 | 24001 => 5,
        _ => return None,
    })
}
pub(crate) fn card_coverage(id: u32) -> &'static str {
    match id {
        21022 | 21026 | 23006 | 23013 => "部分条件",
        _ if card_min(id).is_none() => "仅基础与静态属性",
        _ => "已接入条件",
    }
}
pub(crate) fn known_set(id: u16) -> bool {
    matches!(id,101|102|104..=111|113..=118|120..=122|124|130|301..=304|306..=319)
}
fn required(id: u16, tier: usize) -> usize {
    match id {
        311 => 5,
        312 | 314 | 317 | 318 => 2,
        301..=319 => 3,
        _ if tier == 2 => 1,
        101 => 0,
        110 => 1,
        106 | 113 | 115 | 120 | 121 => 3,
        117 | 124 => 6,
        130 => 5,
        _ => 2,
    }
}
impl Worn<'_> {
    pub(super) fn display(
        &self,
        u: &mut Unit,
        model: u32,
        view: &mut Value,
    ) -> Result<(), Invalid> {
        let p = &self.build.stats;
        let cone = self.t.light_cones.get(&p.cone_id);
        let rank = if cone.is_some() {
            self.spec["cone"]["rank"].as_u64().unwrap_or(1)
        } else {
            0
        };
        let cost = if cone.is_some_and(|x| x.rarity == 5) {
            if self.copies {
                rank
            } else {
                1
            }
        } else {
            0
        };
        let label = match u.card {
            _ if cone.is_none() => "未装备",
            _ if !p.matched => "命途不符，仅基础属性",
            id if model == 4 && new_card(id).is_some() => "部分条件",
            id => card_coverage(id),
        };
        let mut names = vec![];
        for (sid, count) in &self.build.sets {
            let count = *count;
            if count < 2 || model == 1 {
                continue;
            }
            let id = sid.parse().map_err(|_| Invalid::Definition)?;
            let tier = if count >= 4 { 4 } else { 2 };
            let mut mode = "静态";
            if let Some(params) = self
                .t
                .nanoka_relicset
                .get(sid)
                .and_then(|x| x.get(&tier.to_string()))
                .filter(|_| {
                    known_set(id)
                        || model == 4 && matches!(id, 125 | 127 | 129 | 132 | 133 | 325 | 329)
                })
            {
                let need = match (id, tier) {
                    (125 | 132, 4) => 3,
                    (129, 4) => 4,
                    (133, 4) | (325, 2) => 5,
                    (329, 2) => 3,
                    _ => required(id, tier),
                };
                if params.len() < need || id == 129 && tier == 4 && params[1] <= 0. {
                    return Err(Invalid::Definition);
                }
                u.sets.push((id, params.clone()));
                if tier == 4 {
                    u.four = id;
                }
                if tier == 4 || id >= 300 || matches!(id, 106 | 115 | 117) {
                    mode = if matches!(id, 117 | 125 | 127 | 132) || id == 130 && model != 4 {
                        "部分条件"
                    } else {
                        "含条件"
                    };
                }
            }
            names.push(format!("{} ×{tier} · {mode}", self.t.sets[sid].name_zh));
        }
        for field in [
            "atk",
            "hp",
            "def",
            "spd",
            "crit_rate",
            "crit_dmg",
            "energy_cap",
            "warnings",
        ] {
            view[field] = self.build.view[field].clone();
        }
        if model >= 2 {
            view["warnings"].as_array_mut().unwrap().retain(|w| {
                !w.as_str()
                    .is_some_and(|s| s.starts_with("Cone ") || s.starts_with("Set "))
            });
        }
        view["coverage"]["sets"] = json!(names);
        view["coverage"]["cone"] = label.into();
        view["source"] = json!("库存");
        view["cone"] = json!(cone.map_or("无光锥", |x| x.name.as_str()));
        view["coneId"] = json!(cone.map(|_| &p.cone_id));
        view["rank"] = rank.into();
        view["coneGold"] = cost.into();
        view["gold"] = json!(cost + view["characterGold"].as_u64().unwrap());
        view["loadout"] = json!({"cone":self.spec["cone"],"relics":self.spec["relics"]});
        view["relics"] = json!(self.spec["relics"].as_array().unwrap().len());
        Ok(())
    }
}
// Apply only once per fight. Team-wide effects are accumulated in slot order.
pub(super) fn prepare(team: &mut [Unit], model: u32) -> Result<(), Invalid> {
    let speed = team
        .iter()
        .find(|u| u.kit == Kit::Break)
        .map_or(0., |u| u.params[3][0]);
    let aura = team
        .iter()
        .filter(|u| u.card == 20005)
        .map(|u| u.cp[0])
        .fold(0., f64::max);
    for i in 0..team.len() {
        if team[i].kit != Kit::Break {
            team[i].passive = team[i].base_spd * speed;
        }
        if model == 1 {
            continue;
        }
        let u = &team[i];
        let mut attack = aura;
        let mut crit = 0.;
        let mut cd = 0.;
        let mut hit = u.hit;
        let mut be = u.be;
        let mut all = u.all_damage;
        let mut element = u.bonus;
        let mut start = u.start;
        if u.card == 21034 {
            all += u.cp[0] * u.cap.min(u.cp[1]);
        }
        if u.four == 124 {
            let x = u.set(124).unwrap();
            crit += if u.spd < x[2] {
                x[4]
            } else if u.spd < x[1] {
                x[3]
            } else {
                0.
            };
        }
        if u.four == 130 {
            let x = u.set(130).unwrap();
            crit += if u.spd >= x[1] {
                x[3]
            } else if u.spd >= x[0] {
                x[2]
            } else {
                0.
            };
        }
        if let Some(x) = u.set(314) {
            if team
                .iter()
                .enumerate()
                .any(|(j, v)| i != j && v.path == u.path)
            {
                crit += x[1];
            }
        }
        if let Some(x) = u.set(318) {
            if u.kit == Kit::Lord {
                cd += x[1];
            }
        }
        if let Some(x) = u.set(319) {
            if u.hp >= x[1] {
                cd += x[2];
            }
        }
        for (j, v) in team.iter().enumerate() {
            match v.kit {
                Kit::Shred => hit += v.trace[1][0],
                Kit::Advance => all += v.trace[2][0],
                Kit::Break => be += v.trace[0][0],
                Kit::Haste if u.element == Element::Fire => element += v.trace[1][0],
                _ => (),
            }
            if v.card == 20008 {
                start += v.cp[0];
            }
            if v.card == 21011 && v.element == u.element {
                all += v.cp[0];
            }
            if let Some(x) = v.set(310) {
                if v.resistance >= x[1] {
                    cd += x[2];
                }
            }
            if let Some(x) = v.set(312) {
                if j != i && v.element == u.element {
                    all += x[1];
                }
            }
            if let Some(x) = v.set(317) {
                if i == 0 && j != i {
                    attack += x[1];
                }
            }
        }
        if let Some(x) = u.set(303) {
            attack += x[2].min(x[1] * hit);
        }
        let u = &mut team[i];
        u.start = start;
        u.atk += u.base_atk * attack;
        u.crit += crit;
        u.cd += cd;
        u.hit = 1. + hit;
        u.be = be;
        u.bonus = element + all;
        u.thunder += all;
        if u.kit == Kit::Break {
            let x = &u.trace[2];
            if x[1] <= 0. {
                return Err(Invalid::Definition);
            }
            u.params[1][0] += x[3].min(((be - x[0] + 1e-9) / x[1]).trunc().max(0.) * x[2]);
        }
    }
    Ok(())
}
pub(super) fn bonuses(u: &mut Unit) {
    let cp = &u.cp;
    match u.card {
        20001 => u.heal -= cp[0],
        20002 | 21017 => {
            u.basic_bonus += cp[0];
            u.skill += cp[0];
        }
        20006 => u.ult += cp[0],
        21013 => {
            u.ult += cp[0];
            u.start += cp[1];
        }
        21014 => u.heal += cp[2].min(u.resistance * cp[1]),
        23010 => {
            u.skill += cp[1];
            u.ult += cp[1];
        }
        _ => (),
    }
    if u.four == 107 {
        u.skill += u.set(107).unwrap()[0];
    }
    if u.set(115).is_some() {
        u.follow += 0.2;
    }
    if u.set(117).is_some() {
        u.debuff += 0.12;
    }
    if u.four == 122 {
        let x = u.set(122).unwrap()[0];
        u.skill += x;
        u.ult += x;
    }
    if u.kit == Kit::Shred {
        u.debuff += u.trace[0][0];
    }
}
