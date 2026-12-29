//! Numeric archive inputs only. No artwork, URLs, or executable skill text.
use crate::Element;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Archive {
    pub version: String,
    pub seasons: Vec<Season>,
    pub monsters: BTreeMap<u32, Monster>,
}
#[derive(Deserialize, Serialize, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Maze,
    Story,
    Boss,
}
#[derive(Deserialize)]
pub struct Season {
    pub id: String,
    pub mode: Mode,
    pub name: String,
    pub start: Option<String>,
    pub end: Option<String>,
    pub levels: Vec<Floor>,
    #[serde(default)]
    pub effects: Vec<Bonus>,
}
#[derive(Deserialize)]
pub struct Bonus {
    pub name: String,
    pub params: Vec<f64>,
}
#[derive(Deserialize)]
pub struct Floor {
    pub number: u8,
    pub extra: bool,
    pub rounds: Option<u32>,
    pub goals: Vec<String>,
    pub env: String,
    pub nodes: Vec<Node>,
}
#[derive(Deserialize)]
pub struct Node {
    pub waves: Vec<Wave>,
}
#[derive(Deserialize)]
pub struct Wave {
    pub level: u16,
    pub ids: Vec<u32>,
    pub field: Option<usize>,
    pub cap: Option<usize>,
    pub stats: BTreeMap<u32, EnemyStats>,
}
/// Wire order: HP, speed, toughness, effect resistance (%), attack, defense.
#[derive(Deserialize)]
pub struct EnemyStats(
    pub u64,
    pub Option<f64>,
    pub Option<f64>,
    pub f64,
    pub f64,
    pub f64,
);
#[derive(Deserialize)]
pub struct Monster {
    pub name: String,
    pub rank: String,
    pub weak: Vec<Element>,
    pub phases: Vec<f64>,
}
