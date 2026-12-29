use crate::{CharacterDefinition, Element, Growth, Path, SkillInputs};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "UPPERCASE")]
pub enum Slot {
    Head,
    Hand,
    Body,
    Foot,
    Neck,
    Object,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stat {
    HPDelta,
    AttackDelta,
    DefenceDelta,
    SpeedDelta,
    HPAddedRatio,
    AttackAddedRatio,
    DefenceAddedRatio,
    SpeedAddedRatio,
    CriticalChanceBase,
    CriticalDamageBase,
    StatusResistanceBase,
    StatusProbabilityBase,
    BreakDamageAddedRatioBase,
    HealRatioBase,
    SPRatioBase,
    ElationDamageAddedRatioBase,
    HealTakenRatio,
    BaseSpeed,
    AllDamageTypeAddedRatio,
    FireAddedRatio,
    WindAddedRatio,
    PhysicalAddedRatio,
    ThunderAddedRatio,
    QuantumAddedRatio,
    ImaginaryAddedRatio,
    IceAddedRatio,
}
impl Element {
    pub fn bonus(self) -> Stat {
        match self {
            Self::Fire => Stat::FireAddedRatio,
            Self::Wind => Stat::WindAddedRatio,
            Self::Physical => Stat::PhysicalAddedRatio,
            Self::Thunder => Stat::ThunderAddedRatio,
            Self::Quantum => Stat::QuantumAddedRatio,
            Self::Imaginary => Stat::ImaginaryAddedRatio,
            Self::Ice => Stat::IceAddedRatio,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Property {
    #[serde(rename = "type")]
    pub stat: Stat,
    pub value: f64,
}

#[derive(Debug, Default, Clone)]
pub struct Modifiers(BTreeMap<Stat, f64>);
impl Modifiers {
    pub fn entries(&self) -> impl Iterator<Item = (Stat, f64)> + '_ {
        self.0.iter().map(|(&k, &v)| (k, v))
    }
    pub fn get(&self, key: Stat) -> f64 {
        self.0.get(&key).copied().unwrap_or_default()
    }
    pub fn add(&mut self, key: Stat, value: f64) {
        *self.0.entry(key).or_default() += value;
    }
    pub fn apply(&mut self, properties: &[Property]) {
        for p in properties {
            self.add(p.stat, p.value);
        }
    }
    pub fn combine(&mut self, other: &Self) {
        for (&key, &value) in &other.0 {
            self.add(key, value);
        }
    }
}

#[derive(Deserialize)]
pub struct Line {
    pub base: f64,
    pub step: f64,
}
impl Line {
    pub fn at(&self, g: Growth) -> f64 {
        g.value(self.base, self.step)
    }
}
#[derive(Deserialize)]
pub struct CharacterGrowth {
    pub hp: Line,
    pub atk: Line,
    pub def: Line,
    pub spd: Line,
    pub crit_rate: Line,
    pub crit_dmg: Line,
    pub taunt: Line,
}
#[derive(Deserialize)]
pub struct ConeGrowth {
    pub hp: Line,
    pub atk: Line,
    pub def: Line,
}
#[derive(Deserialize)]
pub struct Promotions<T> {
    pub values: [T; 7],
}
impl<T> Promotions<T> {
    pub fn row(&self, g: Growth) -> &T {
        &self.values[usize::from(g.ascension())]
    }
}
#[derive(Deserialize)]
pub struct LightConeDef {
    pub name: String,
    pub path: Path,
    pub rarity: u8,
}
#[derive(Deserialize)]
pub struct ConeRanks {
    pub properties: Vec<Vec<Property>>,
    pub params: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
pub struct RelicDef {
    #[serde(rename = "type")]
    pub slot: Slot,
    pub main_affix_id: String,
    pub sub_affix_id: String,
    pub set_id: String,
    pub max_level: u8,
    pub rarity: u8,
}
#[derive(Deserialize)]
pub struct Affix {
    pub base: f64,
    pub step: f64,
    pub property: Stat,
    pub step_num: Option<u8>,
}
#[derive(Deserialize)]
pub struct AffixGroup {
    pub affixes: BTreeMap<String, Affix>,
}
#[derive(Deserialize)]
pub struct SetDef {
    pub name_zh: String,
    pub properties: Vec<Vec<Property>>,
}

pub struct EquipmentTables {
    pub character_promotions: BTreeMap<String, Promotions<CharacterGrowth>>,
    pub light_cone_promotions: BTreeMap<String, Promotions<ConeGrowth>>,
    pub light_cones: BTreeMap<String, LightConeDef>,
    pub light_cone_ranks: BTreeMap<String, ConeRanks>,
    pub relics: BTreeMap<String, RelicDef>,
    pub relic_main_affixes: BTreeMap<String, AffixGroup>,
    pub relic_sub_affixes: BTreeMap<String, AffixGroup>,
    pub sets: BTreeMap<String, SetDef>,
    pub nanoka_relicset: BTreeMap<String, BTreeMap<String, Vec<f64>>>,
}

/// Owned compilation inputs, independent of the lifetime of the snapshot reader.
pub struct CharacterInputs {
    pub definition: CharacterDefinition,
    pub bonuses: Modifiers,
    pub skills: SkillInputs,
    pub enhanced: Vec<f64>,
    /// Additional skills linked to the base tree, after rank adjustments.
    pub linked: BTreeMap<String, crate::SkillInput>,
    pub traces: [Vec<f64>; 3],
}

/// Read-only numerical inputs shared by panel, classic battle and inventory use cases.
pub trait BuildSource {
    fn snapshot(&self) -> &str;
    fn tables(&self) -> &EquipmentTables;
    fn definition(&self, id: &str) -> Option<&CharacterDefinition>;
    fn training(&self, id: &str) -> Option<([u8; 4], Modifiers)>;
    fn params(&self, id: &str, slot: usize, level: u8) -> Option<&[f64]>;
    fn anchor(&self, id: &str) -> Option<&str>;
    fn profile(&self, id: &str) -> Option<&Profile>;
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Profile {
    pub source: String,
    pub weights: BTreeMap<Stat, f64>,
    pub mains: BTreeMap<Slot, Vec<Stat>>,
}
impl Slot {
    pub const ALL: [Self; 6] = [
        Self::Head,
        Self::Hand,
        Self::Body,
        Self::Foot,
        Self::Neck,
        Self::Object,
    ];
    pub fn scan(s: &str) -> Option<Self> {
        Some(match s {
            "Head" => Self::Head,
            "Hands" => Self::Hand,
            "Body" => Self::Body,
            "Feet" => Self::Foot,
            "Planar Sphere" => Self::Neck,
            "Link Rope" => Self::Object,
            _ => return None,
        })
    }
}
impl Stat {
    pub fn flat(self) -> bool {
        matches!(
            self,
            Self::HPDelta | Self::AttackDelta | Self::DefenceDelta | Self::SpeedDelta
        )
    }
    pub fn scan(s: &str, alias: bool) -> Option<Self> {
        use Stat::*;
        Some(match s {
            "HP" => HPDelta,
            "ATK" => AttackDelta,
            "DEF" => DefenceDelta,
            "SPD" => SpeedDelta,
            "HP_" => HPAddedRatio,
            "ATK_" => AttackAddedRatio,
            "DEF_" => DefenceAddedRatio,
            "CRIT Rate" => CriticalChanceBase,
            "CRIT DMG" => CriticalDamageBase,
            "Effect RES" => StatusResistanceBase,
            "Effect Hit Rate" => StatusProbabilityBase,
            "Break Effect" => BreakDamageAddedRatioBase,
            "Outgoing Healing Boost" => HealRatioBase,
            "Energy Regeneration Rate" => SPRatioBase,
            "Physical DMG Boost" => PhysicalAddedRatio,
            "Fire DMG Boost" => FireAddedRatio,
            "Ice DMG Boost" => IceAddedRatio,
            "Lightning DMG Boost" => ThunderAddedRatio,
            "Wind DMG Boost" => WindAddedRatio,
            "Quantum DMG Boost" => QuantumAddedRatio,
            "Imaginary DMG Boost" => ImaginaryAddedRatio,
            _ if alias => return Self::scan(s.strip_suffix('_')?, false),
            _ => return None,
        })
    }
}
