//! Domain vocabulary. No filesystem, service or character registration dependencies.
pub mod archive;
pub mod equipment;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct CharacterId(String);

impl TryFrom<String> for CharacterId {
    type Error = &'static str;
    fn try_from(id: String) -> Result<Self, Self::Error> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid character id");
        }
        Ok(Self(id))
    }
}

impl CharacterId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Element {
    Wind,
    Physical,
    Fire,
    Ice,
    Thunder,
    Imaginary,
    Quantum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Path {
    Warrior,
    Rogue,
    Mage,
    Shaman,
    Warlock,
    Knight,
    Priest,
    Memory,
    Elation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSpec {
    Enemy,
    All,
    Team,
    Ally,
    Other,
    Blast,
    Bounce,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharacterDefinition {
    pub id: CharacterId,
    pub name: String,
    pub element: Element,
    pub path: Path,
    pub rarity: u8,
    #[serde(rename = "max_sp")]
    pub energy_cap: Option<u32>,
    pub skill_trees: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eidolon(u8);

impl TryFrom<u8> for Eidolon {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        (value <= 6)
            .then_some(Self(value))
            .ok_or("eidolon outside 0..=6")
    }
}

impl Eidolon {
    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Growth {
    level: u8,
    ascension: u8,
}

impl Growth {
    /// At a shared boundary the lower promotion is implicit; both are legal if explicit.
    pub fn new(level: u8, ascension: Option<u8>) -> Option<Self> {
        const CAPS: [u8; 7] = [20, 30, 40, 50, 60, 70, 80];
        let a = ascension
            .map(usize::from)
            .unwrap_or_else(|| CAPS.partition_point(|&cap| cap < level));
        let low = if a == 0 { 1 } else { *CAPS.get(a - 1)? };
        (low..=*CAPS.get(a)?).contains(&level).then_some(Self {
            level,
            ascension: a as u8,
        })
    }
    pub fn ascension(self) -> u8 {
        self.ascension
    }
    pub fn value(self, base: f64, step: f64) -> f64 {
        base + f64::from(self.level - 1) * step
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillInput {
    pub level: u8,
    pub params: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillInputs {
    pub basic: SkillInput,
    pub skill: SkillInput,
    pub ult: SkillInput,
    pub talent: SkillInput,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotion_boundaries_and_growth() {
        for (i, cap) in [20, 30, 40, 50, 60, 70].into_iter().enumerate() {
            assert_eq!(Growth::new(cap, None).unwrap().ascension(), i as u8);
            assert!(Growth::new(cap, Some(i as u8 + 1)).is_some());
            assert!(Growth::new(cap - 1, Some(i as u8 + 1)).is_none());
            assert!(Growth::new(cap + 1, Some(i as u8)).is_none());
        }
        assert!(Growth::new(0, None).is_none());
        assert!(Growth::new(81, None).is_none());
        assert!(Growth::new(80, Some(7)).is_none());
        assert_eq!(Growth::new(80, None).unwrap().value(10.0, 0.5), 49.5);
    }

    #[test]
    fn rejects_invalid_rank_and_wrong_id_namespace() {
        assert!(Eidolon::try_from(6).is_ok());
        assert!(Eidolon::try_from(7).is_err());
        assert!(CharacterId::try_from("e1".to_owned()).is_err());
        assert!(CharacterId::try_from(String::new()).is_err());
    }
}
