use super::*;
use serde_json::{json, Value};
use star_domain::CharacterDefinition;
use Stat::*;

pub fn key(v: &Value) -> Result<String> {
    if let Some(n) = v.as_u64() {
        return Ok(n.to_string());
    }
    v.as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .map(String::from)
        .ok_or(Invalid::Definition)
}
pub(super) fn integer(v: &Value, k: &str, default: u8) -> Result<u8> {
    v.get(k).map_or(Ok(default), |x| {
        x.as_u64()
            .and_then(|n| n.try_into().ok())
            .ok_or(Invalid::Affix)
    })
}
pub(super) fn growth(v: &Value) -> Result<(u8, Growth)> {
    let level = integer(v, "level", 80)?;
    let a = if v["ascension"].is_null() {
        None
    } else {
        Some(integer(v, "ascension", 0)?)
    };
    Ok((level, Growth::new(level, a).ok_or(Invalid::Definition)?))
}
pub(super) fn list<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    v.get(k).map_or(Ok(&[][..]), |x| {
        x.as_array().map(Vec::as_slice).ok_or(Invalid::Affix)
    })
}
pub fn sub_value(row: &Affix, entry: &Value, upgrades: u8, display: bool) -> Result<(u8, f64)> {
    let steps = row.step_num.ok_or(Invalid::Affix)?;
    if let Some(value) = entry.get("display") {
        if !display
            || entry
                .as_object()
                .is_none_or(|m| m.len() != 2 || !m.contains_key("id"))
        {
            return Err(Invalid::Affix);
        }
        let x = value.as_f64().ok_or(Invalid::Affix)?;
        let unit = if matches!(
            row.property,
            HPDelta | AttackDelta | DefenceDelta | SpeedDelta
        ) {
            1.
        } else {
            0.001
        };
        let cap = row.base + row.step * f64::from(steps);
        for n in 1..=1 + upgrades {
            if x > 0.
                && x <= cap * f64::from(n) + 1e-7
                && x + unit >= row.base * f64::from(n) - 1e-7
            {
                return Ok((n, x));
            }
        }
        return Err(Invalid::Affix);
    }
    let count = integer(entry, "count", 0)?;
    let step = integer(entry, "step", 255)?;
    if !(1..=1 + upgrades).contains(&count) || u16::from(step) > u16::from(count) * u16::from(steps)
    {
        return Err(Invalid::Affix);
    }
    Ok((
        count,
        row.base * f64::from(count) + row.step * f64::from(step),
    ))
}
#[derive(Default)]
pub struct Affixes {
    pub mods: Modifiers,
    pub sets: Vec<(String, usize)>,
    pub warnings: Vec<String>,
    pub basic: f64,
    pub station: f64,
    pub initial_sp: u8,
}
pub fn affixes(t: &EquipmentTables, items: &[Value], static_mode: bool) -> Result<Affixes> {
    let mut r = Affixes::default();
    let mut slots = BTreeSet::new();
    for item in items {
        let meta = t
            .relics
            .get(&key(&item["id"])?)
            .ok_or(Invalid::Definition)?;
        if !slots.insert(meta.slot) {
            return Err(Invalid::Slot);
        }
        let level = integer(item, "level", 0)?;
        if level > meta.max_level {
            return Err(Invalid::Budget);
        }
        if let Some((_, n)) = r.sets.iter_mut().find(|(s, _)| *s == meta.set_id) {
            *n += 1;
        } else {
            r.sets.push((meta.set_id.clone(), 1));
        }
        let main = t
            .relic_main_affixes
            .get(&meta.main_affix_id)
            .ok_or(Invalid::Definition)?
            .affixes
            .get(&key(&item["main"])?)
            .ok_or(Invalid::Affix)?;
        r.mods
            .add(main.property, main.base + f64::from(level) * main.step);
        let pool = &t
            .relic_sub_affixes
            .get(&meta.sub_affix_id)
            .ok_or(Invalid::Definition)?
            .affixes;
        let mut used = BTreeSet::from([main.property]);
        let mut rolls = 0;
        let subs = list(item, "subs")?;
        for entry in subs {
            let row = pool.get(&key(&entry["id"])?).ok_or(Invalid::Affix)?;
            if !used.insert(row.property) || used.len() > 5 {
                return Err(Invalid::Affix);
            }
            let (count, value) = sub_value(row, entry, level / 3, static_mode)?;
            r.mods.add(row.property, value);
            rolls += usize::from(count);
            if entry.get("display").is_some() && r.warnings.is_empty() {
                r.warnings.push("Displayed substats: approximate".into());
            }
        }
        budget(meta.rarity, level, subs.len(), rolls)?;
    }
    for (id, n) in &r.sets {
        if *n < 2 {
            continue;
        }
        let set = t.sets.get(id).ok_or(Invalid::Definition)?;
        let param = |tier: &str, i: usize| {
            t.nanoka_relicset
                .get(id)
                .and_then(|s| s.get(tier))
                .and_then(|p| p.get(i))
                .copied()
                .ok_or(Invalid::Definition)
        };
        match id.as_str() {
            "102" => {
                if *n >= 4 {
                    r.basic = param("4", 1)?;
                }
            }
            "101" => {
                if *n >= 4 {
                    r.initial_sp = 1;
                }
            }
            "113" | "114" if *n < 4 => (),
            _ if static_mode => r.warnings.push(format!("Set {id}: static properties only")),
            _ => return Err(Invalid::Definition),
        }
        if id == "301" {
            r.station = param("2", 2)?;
        }
        for tier in set.properties.iter().take(n / 2) {
            r.mods.apply(tier);
        }
    }
    Ok(r)
}
fn properties(mods: &Modifiers) -> Value {
    Value::Object(
        mods.entries()
            .map(|(k, x)| (format!("{k:?}"), json!(x)))
            .collect(),
    )
}
pub struct Build {
    pub stats: Panel,
    pub view: Value,
    pub opening_crit: f64,
    pub crit_turns: usize,
    pub initial_sp: u8,
    pub sets: Vec<(String, usize)>,
}
pub(super) fn compute(
    t: &EquipmentTables,
    c: &CharacterDefinition,
    spec: &Value,
    training: Option<&Modifiers>,
) -> Result<Build> {
    let (level, g) = if training.is_some() {
        (80, Growth::new(80, None).unwrap())
    } else {
        growth(spec)?
    };
    let base = t
        .character_promotions
        .get(c.id.as_str())
        .ok_or(Invalid::Definition)?
        .row(g);
    let static_mode = spec["equipment_mode"] == "static";
    let Affixes {
        mut mods,
        mut warnings,
        basic,
        station,
        initial_sp,
        sets,
    } = affixes(t, list(spec, "relics")?, static_mode)?;
    if let Some(b) = training {
        mods.combine(b);
    }
    let (mut hp, mut atk, mut def) = (base.hp.at(g), base.atk.at(g), base.def.at(g));
    let (mut cone_id, mut matched, mut cone_params) = (String::new(), false, vec![]);
    let (mut opening_crit, mut crit_turns) = (0., 0);
    let cone = &spec["cone"];
    if !cone.is_null() && !cone.as_object().is_some_and(|o| o.is_empty()) {
        cone_id = key(&cone["id"])?;
        let (_, cg) = growth(cone)?;
        let rank = integer(cone, "rank", 1)?;
        if !(1..=5).contains(&rank) {
            return Err(Invalid::Cone);
        }
        let i = usize::from(rank - 1);
        let extra = t
            .light_cone_promotions
            .get(&cone_id)
            .ok_or(Invalid::Cone)?
            .row(cg);
        hp += extra.hp.at(cg);
        atk += extra.atk.at(cg);
        def += extra.def.at(cg);
        matched = t.light_cones.get(&cone_id).ok_or(Invalid::Cone)?.path == c.path;
        if matched {
            let rows = t.light_cone_ranks.get(&cone_id).ok_or(Invalid::Cone)?;
            cone_params = rows.params.get(i).ok_or(Invalid::Cone)?.clone();
            match cone_id.as_str() {
                "20000" => {
                    opening_crit = *cone_params.first().ok_or(Invalid::Cone)?;
                    crit_turns = *cone_params.get(1).ok_or(Invalid::Cone)? as usize;
                }
                "20001" => mods.add(HealRatioBase, *cone_params.first().ok_or(Invalid::Cone)?),
                _ if static_mode => {
                    mods.apply(rows.properties.get(i).ok_or(Invalid::Cone)?);
                    warnings.push(format!("Cone {cone_id}: static properties only"));
                }
                _ => warnings.push(format!("Cone {cone_id}: passive not modeled")),
            }
        } else {
            warnings.push("Cone path mismatch: base stats only".into());
        }
    }
    let spd = base.spd.at(g) + if static_mode { mods.get(BaseSpeed) } else { 0. };
    let mut props = properties(&mods);
    if basic != 0. {
        props["basic_bonus"] = json!(basic);
    }
    if initial_sp > 0 {
        props["initial_sp"] = json!(initial_sp);
    }
    if matched && cone_id == "20000" {
        props["opening_crit"] = json!(opening_crit);
        props["crit_turns"] = json!(crit_turns);
    }
    let stat = |x: f64, ratio, flat| x * (1. + mods.get(ratio)) + mods.get(flat);
    let stats = Panel {
        hp: stat(hp, HPAddedRatio, HPDelta),
        atk: stat(atk, AttackAddedRatio, AttackDelta),
        def: stat(def, DefenceAddedRatio, DefenceDelta),
        spd: stat(spd, SpeedAddedRatio, SpeedDelta),
        crit_rate: base.crit_rate.at(g) + mods.get(CriticalChanceBase),
        crit_dmg: base.crit_dmg.at(g) + mods.get(CriticalDamageBase),
        base_atk: atk,
        base_hp: hp,
        base_def: def,
        base_spd: spd,
        taunt: base.taunt.at(g),
        mods,
        basic_bonus: basic,
        station,
        cone_id,
        cone_params,
        matched,
    };
    let view = json!({"id":c.id.as_str(),"name":c.name,"element":c.element,"level":level,"energy_cap":c.energy_cap,"hp":stats.hp,"atk":stats.atk,"def":stats.def,"spd":stats.spd,"crit_rate":stats.crit_rate,"crit_dmg":stats.crit_dmg,"taunt":stats.taunt,"mods":props,"warnings":warnings});
    Ok(Build {
        stats,
        view,
        opening_crit,
        crit_turns,
        initial_sp,
        sets,
    })
}
pub fn compile(db: &dyn BuildSource, spec: &Value) -> Result<Build> {
    let id = key(&spec["id"])?;
    let c = db.definition(&id).ok_or(Invalid::Definition)?;
    let training = if spec["training"] == "max" {
        Some(db.training(&id).ok_or(Invalid::Definition)?)
    } else {
        None
    };
    let mut b = compute(db.tables(), c, spec, training.as_ref().map(|(_, m)| m))?;
    if let Some(([basic, skill, ult, talent], mods)) = training {
        b.view["training"] = json!({"levels":{"basic":basic,"skill":skill,"ult":ult,"talent":talent},"bonuses":properties(&mods)});
    }
    Ok(b)
}
pub fn viewer_panel(db: &dyn BuildSource, spec: &Value) -> Result<Value> {
    if !spec.is_object() {
        return Err(Invalid::Definition);
    }
    let mut spec = spec.clone();
    spec["equipment_mode"] = json!("static");
    let mut v = compile(db, &spec)?.view;
    if spec["training"] == "max" {
        v["without_gear"] = compile(
            db,
            &json!({"id":v["id"],"training":"max","equipment_mode":"static"}),
        )?
        .view;
    }
    Ok(v)
}

/// The supplied modifiers must be those of the single validated piece, not the wearer.
pub(super) fn preview(
    t: &EquipmentTables,
    item: &Value,
    mods: &Modifiers,
) -> Result<Vec<(Stat, f64)>> {
    let meta = t
        .relics
        .get(&key(&item["id"])?)
        .ok_or(Invalid::Definition)?;
    let rows = list(item, "preview")?;
    let remaining = (meta.max_level / 3)
        .checked_sub(integer(item, "level", 0)? / 3)
        .ok_or(Invalid::Budget)?;
    if rows.len() > usize::from(remaining).min(4usize.saturating_sub(list(item, "subs")?.len())) {
        return Err(Invalid::Budget);
    }
    let mut used: BTreeSet<_> = mods.entries().map(|(k, _)| k).collect();
    let pool = &t
        .relic_sub_affixes
        .get(&meta.sub_affix_id)
        .ok_or(Invalid::Definition)?
        .affixes;
    rows.iter()
        .map(|entry| {
            let row = pool.get(&key(&entry["id"])?).ok_or(Invalid::Affix)?;
            if !used.insert(row.property) || entry.get("display").is_none() {
                return Err(Invalid::Affix);
            }
            Ok((row.property, sub_value(row, entry, 0, true)?.1))
        })
        .collect()
}
