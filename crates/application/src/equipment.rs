//! Equipment compilation. Preview rolls are not part of an equipped item.
pub mod build;
pub mod inventory;
pub mod optimize;
pub mod scoring;
use serde::Serialize;
use star_domain::{equipment::*, Element, Growth, Path};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize)]
pub struct SubStat {
    pub id: u8,
    pub count: u8,
    pub step: u8,
}
#[derive(Debug, Clone, Serialize)]
pub struct Relic {
    pub id: String,
    pub level: u8,
    pub main: u8,
    pub subs: Vec<SubStat>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Cone {
    pub id: String,
    pub level: u8,
    pub rank: u8,
}
#[derive(Debug, Clone, Serialize)]
pub struct Loadout {
    pub cone: Cone,
    pub relics: Vec<Relic>,
}

pub struct Panel {
    pub hp: f64,
    pub atk: f64,
    pub def: f64,
    pub spd: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    pub base_atk: f64,
    pub base_hp: f64,
    pub base_def: f64,
    pub taunt: f64,
    pub base_spd: f64,
    pub mods: Modifiers,
    pub basic_bonus: f64,
    pub station: f64,
    pub cone_id: String,
    pub cone_params: Vec<f64>,
    pub matched: bool,
}

#[derive(Debug, PartialEq)]
pub enum Invalid {
    Definition,
    Slot,
    Affix,
    Budget,
    Cone,
}
type Result<T> = std::result::Result<T, Invalid>;

pub fn example(path: Path, element: Element, role: &str, variant: usize) -> Result<Loadout> {
    let pair = match path {
        Path::Rogue => ["21003", "23001"],
        Path::Priest => ["21000", "23013"],
        Path::Shaman => ["21004", "23003"],
        Path::Warrior => ["21012", "23002"],
        Path::Mage => ["21020", "23010"],
        Path::Warlock => ["21008", "23006"],
        Path::Knight => ["21002", "23005"],
        Path::Memory => ["21050", "23036"],
        Path::Elation => ["21064", "23053"],
    };
    let cone = Cone {
        id: pair.get(variant).ok_or(Invalid::Cone)?.to_string(),
        level: 80,
        rank: 1,
    };
    let orb = match element {
        Element::Physical => 4,
        Element::Fire => 5,
        Element::Ice => 6,
        Element::Thunder => 7,
        Element::Wind => 8,
        Element::Quantum => 9,
        Element::Imaginary => 10,
    };
    let healer = role == "治疗";
    let mains = [
        1,
        1,
        if healer { 6 } else { 4 },
        4,
        if healer { 1 } else { orb },
        if healer || role == "辅助" { 2 } else { 4 },
    ];
    let relics = ["61021", "61022", "61023", "61024", "63015", "63016"]
        .into_iter()
        .zip(mains)
        .enumerate()
        .map(|(i, (id, main))| {
            let entries = match (i, main) {
                (2, 4) => [(2, 1), (9, 4), (7, 2), (5, 2)],
                (3, _) => [(8, 3), (9, 3), (4, 1), (5, 2)],
                (5, 4) => [(8, 3), (9, 3), (7, 2), (2, 1)],
                _ => [(8, 2), (9, 3), (7, 2), (5, 2)],
            };
            Relic {
                id: id.into(),
                level: 15,
                main,
                subs: entries
                    .into_iter()
                    .map(|(id, count)| SubStat {
                        id,
                        count,
                        step: count,
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Loadout { cone, relics })
}

fn budget(rarity: u8, level: u8, lines: usize, rolls: usize) -> Result<()> {
    let available = usize::from(rarity.saturating_sub(1)) + usize::from(level / 3);
    if lines > 4
        || lines > available
        || rolls < lines
        || rolls - lines > available.saturating_sub(4)
    {
        Err(Invalid::Budget)
    } else {
        Ok(())
    }
}

pub fn panel(t: &EquipmentTables, input: &CharacterInputs, loadout: &Loadout) -> Result<Panel> {
    let spec =
        serde_json::json!({"cone":loadout.cone,"relics":loadout.relics,"equipment_mode":"static"});
    Ok(build::compute(t, &input.definition, &spec, Some(&input.bonuses))?.stats)
}

#[test]
fn omitted_lines_do_not_buy_upgrades() {
    assert!(budget(5, 15, 4, 9).is_ok());
    assert!(budget(5, 15, 1, 6).is_ok());
    assert_eq!(budget(5, 15, 1, 7), Err(Invalid::Budget));
    assert_eq!(budget(4, 0, 4, 4), Err(Invalid::Budget));
}
