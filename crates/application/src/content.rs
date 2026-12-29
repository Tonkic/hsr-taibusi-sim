//! Explicit model-2 registration. Display variants are not a battle admission check.
pub(crate) mod battle;
mod roster4;
use crate::equipment::{example, panel, Invalid, Panel};
use serde_json::{json, Value};
use star_domain::{
    equipment::{CharacterInputs, EquipmentTables},
    CharacterId, Eidolon,
};
use std::collections::BTreeMap;

pub const DEFAULTS: [[&str; 4]; 2] = [
    ["1002", "1013", "1202", "1105"],
    ["1206", "1103", "1106", "1110"],
];
const PROFILES: [(&str, &str); 15] = [
    ("1002", "输出"),
    ("1105", "治疗"),
    ("1013", "群攻"),
    ("1103", "群攻"),
    ("1106", "辅助"),
    ("1202", "辅助"),
    ("1206", "输出"),
    ("1110", "治疗"),
    ("1009", "辅助"),
    ("1109", "输出"),
    ("1003", "群攻"),
    ("1101", "辅助"),
    ("1102", "输出"),
    ("1303", "辅助"),
    ("1204", "群攻"),
];
const EXTRA: [(&str, &str); 5] = [
    ("1213", "输出"),
    ("1306", "辅助"),
    ("1217", "治疗"),
    ("1309", "辅助"),
    ("1222", "治疗"),
];
pub(crate) fn admitted(id: &str, model: u32) -> bool {
    (model >= 3 && EXTRA.iter().any(|x| x.0 == id))
        || (model == 4 && roster4::lookup(id).is_some())
        || (PROFILES.iter().any(|x| x.0 == id) && (model >= 2 || id != "1204"))
}

pub struct Entry {
    pub input: CharacterInputs,
    pub panels: [Panel; 2],
    pub ranks: Vec<CharacterInputs>,
    pub role: &'static str,
    pub public: [Value; 2],
}
pub struct Roster(pub BTreeMap<String, Entry>);

impl Roster {
    pub fn compile(
        t: &EquipmentTables,
        mut read: impl FnMut(&CharacterId, Eidolon) -> Option<CharacterInputs>,
    ) -> Result<Self, Invalid> {
        Self::compile_rows(t, &mut read, &PROFILES)
    }
    pub fn expand(
        &mut self,
        t: &EquipmentTables,
        mut read: impl FnMut(&CharacterId, Eidolon) -> Option<CharacterInputs>,
    ) -> Result<(), Invalid> {
        self.extend_checked(t, &mut read, &EXTRA, 3)
    }
    pub fn model4(
        &mut self,
        t: &EquipmentTables,
        mut read: impl FnMut(&CharacterId, Eidolon) -> Option<CharacterInputs>,
    ) -> Result<(), Invalid> {
        if !self.expanded() {
            return Err(Invalid::Definition);
        }
        let rows: Vec<_> = roster4::RULES.iter().map(|r| (r.id, r.role)).collect();
        self.extend_checked(t, &mut read, &rows, 4)
    }
    pub(crate) fn full(&self) -> bool {
        self.expanded() && roster4::RULES.iter().all(|r| self.0.contains_key(r.id))
    }
    fn extend_checked(
        &mut self,
        t: &EquipmentTables,
        read: &mut impl FnMut(&CharacterId, Eidolon) -> Option<CharacterInputs>,
        rows: &[(&str, &'static str)],
        model: u32,
    ) -> Result<(), Invalid> {
        let mut extra = Self::compile_rows(t, read, rows)?;
        for e in extra.0.values_mut() {
            for rank in 0..=6 {
                for slot in 0..2 {
                    let (_, view) = e.unit(slot, rank, model, false, None)?;
                    if rank == 0 {
                        e.public[slot] = view;
                    }
                }
            }
        }
        self.0.extend(extra.0);
        Ok(())
    }
    pub(crate) fn expanded(&self) -> bool {
        EXTRA.iter().all(|(id, _)| self.0.contains_key(*id))
    }
    fn compile_rows(
        t: &EquipmentTables,
        read: &mut impl FnMut(&CharacterId, Eidolon) -> Option<CharacterInputs>,
        profiles: &[(&str, &'static str)],
    ) -> Result<Self, Invalid> {
        let mut map = BTreeMap::new();
        for &(id, role) in profiles {
            let key = CharacterId::try_from(id.to_owned()).map_err(|_| Invalid::Definition)?;
            let input = read(&key, Eidolon::try_from(0).unwrap()).ok_or(Invalid::Definition)?;
            let ranks = (1..=6)
                .map(|n| read(&key, Eidolon::try_from(n).unwrap()).ok_or(Invalid::Definition))
                .collect::<Result<Vec<_>, _>>()?;
            let c = &input.definition;
            if c.id != key || ranks.iter().any(|r| r.definition.id != key) {
                return Err(Invalid::Definition);
            }
            let cap = roster4::cap(c)?;
            let s = &input.skills;
            let levels = json!({"basic":s.basic.level,"skill":s.skill.level,"ult":s.ult.level,"talent":s.talent.level});
            let compile = |variant| -> Result<(Panel, Value), Invalid> {
                let gear = example(c.path, c.element, role, variant)?;
                let p = panel(t, &input, &gear)?;
                let card = &gear.cone.id;
                let cone = t.light_cones.get(card).ok_or(Invalid::Cone)?;
                let label = match card.as_str() {
                    _ if !p.matched => "命途不符，仅基础属性",
                    "23006" | "23013" => "部分条件",
                    _ => battle::card_coverage(card.parse().map_err(|_| Invalid::Cone)?),
                };
                let mut sets = vec![];
                for (sid, n) in [("102", 4), ("301", 2)] {
                    let name = &t.sets.get(sid).ok_or(Invalid::Definition)?.name_zh;
                    sets.push(format!("{name} ×{n} · 含条件"));
                }
                let cg = u8::from(c.rarity == 5);
                let lg = u8::from(cone.rarity == 5);
                let view = json!({"id":id,"name":c.name,"element":c.element,"role":role,"eidolon":0,
                    "coverage":{"cone":label,"sets":sets,"levels":levels,"missing":[]},
                    "cone":cone.name,"coneId":card,"rank":gear.cone.rank,"gold":cg+lg,"characterGold":cg,"coneGold":lg,
                    "loadout":gear,"relics":gear.relics.len(),"source":"合成","warnings":[],
                    "atk":p.atk,"hp":p.hp,"def":p.def,"spd":p.spd,"crit_rate":p.crit_rate,"crit_dmg":p.crit_dmg,"energy_cap":cap});
                Ok((p, view))
            };
            let (panel, first) = compile(0)?;
            let (alternate, second) = compile(1)?;
            map.insert(
                id.to_owned(),
                Entry {
                    input,
                    panels: [panel, alternate],
                    ranks,
                    role,
                    public: [first, second],
                },
            );
        }
        Ok(Self(map))
    }

    pub fn public(&self) -> Value {
        self.for_model(2)
    }
    pub(crate) fn for_model(&self, model: u32) -> Value {
        Value::Object(
            self.0
                .iter()
                .filter(|(id, _)| admitted(id, model))
                .map(|(id, e)| (id.clone(), json!(e.public)))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use star_domain::{Element, Path};
    use star_infrastructure::catalog::Catalog;

    #[test]
    #[ignore = "requires frozen STAR_TEST_DATA"]
    fn exact_variants_and_invalid_loadouts() {
        let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
        let db = Catalog::active(&root).unwrap();
        let t = db.equipment();
        let roster = Roster::compile(t, |id, rank| db.inputs(id, rank).ok()).unwrap();
        let path = std::env::var_os("STAR_TEST_REFERENCE")
            .expect("The original roster comparison requires a local reference suite");
        let reference: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let expected = &reference["cases"][0]["response"]["roster"];
        assert_eq!(roster.0.len(), expected.as_object().unwrap().len());
        for (id, e) in &roster.0 {
            for (i, variant) in e.public.iter().enumerate() {
                let original = &expected[id][i];
                for (k, v) in original.as_object().unwrap() {
                    assert_eq!(&variant[k], v, "{id} variant {i}: {k}");
                }
                assert_eq!(variant, original);
            }
        }
        let unit = &roster.0["1002"].input;
        let mut gear = example(Path::Rogue, Element::Wind, "输出", 0).unwrap();
        gear.relics.push(gear.relics[0].clone());
        assert!(matches!(panel(t, unit, &gear), Err(Invalid::Slot)));
        gear.relics.pop();
        gear.relics[0].subs[0].id = 1;
        assert!(matches!(panel(t, unit, &gear), Err(Invalid::Affix)));
        gear.relics[0].subs[0].id = 8;
        gear.cone.id = "21000".into();
        let mismatched = panel(t, unit, &gear).unwrap();
        assert!(!mismatched.matched && mismatched.cone_params.is_empty());
        assert_eq!(
            mismatched
                .mods
                .get(star_domain::equipment::Stat::SPRatioBase),
            0.
        );
        gear.relics.truncate(4);
        let four = panel(t, unit, &gear).unwrap();
        assert_eq!((four.basic_bonus, four.station), (0.1, 0.));
        gear.relics.pop();
        assert_eq!(panel(t, unit, &gear).unwrap().basic_bonus, 0.);
    }
}
