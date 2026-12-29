//! Catalog access is read-only. Updates require an explicit sync operation.
pub mod catalog;
mod combat_data;
pub mod dist;
pub mod guides;
mod library;
pub mod sync;

use sha2::{Digest, Sha256};
use star_domain::archive::Archive;
use std::path::Path;

/// An unpacked release is self-contained. Development keeps the workspace defaults.
pub fn package_root() -> Option<std::path::PathBuf> {
    let parent = std::env::current_exe().ok()?.parent()?.to_owned();
    parent.join("star-package.json").is_file().then_some(parent)
}
pub fn data_root() -> std::path::PathBuf {
    std::env::var_os("STAR_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| package_root().unwrap_or_default().join("data"))
}

pub fn read_archive(root: &Path) -> Result<(Archive, String), catalog::Error> {
    let bytes = std::fs::read(root.join("endgame/endgame.json"))?;
    let archive: Archive = serde_json::from_slice(&bytes)?;
    if archive.seasons.is_empty() || archive.monsters.is_empty() {
        return Err(catalog::Error::Manifest);
    }
    Ok((archive, format!("{:x}", Sha256::digest(&bytes))))
}

#[test]
#[ignore = "requires an isolated STAR_TEST_DATA folder"]
fn frozen_archive() {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let (archive, hash) = read_archive(&root).unwrap();
    assert_eq!(
        hash,
        "035aaf54261ba322e9b80c8cd5990837116ec24049794805afe8f9312e32f783"
    );
    assert_eq!(archive.seasons.len(), 97);
    for wave in archive
        .seasons
        .iter()
        .flat_map(|s| &s.levels)
        .flat_map(|l| &l.nodes)
        .flat_map(|n| &n.waves)
    {
        assert!(wave
            .ids
            .iter()
            .all(|k| wave.stats.contains_key(k) && archive.monsters.contains_key(k)));
    }
}
