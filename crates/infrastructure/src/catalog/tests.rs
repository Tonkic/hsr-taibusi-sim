use super::*;
use serde_json::json;
use tempfile::TempDir;

fn builtin() -> (TempDir, Value) {
    let dir = tempfile::tempdir().unwrap();
    let mut lock = json!({"schema":1,"outputs":{},"counts":{}});
    fs::write(dir.path().join(YAML), b"{}").unwrap();
    lock["outputs"][YAML] = digest(b"{}").into();
    for table in TABLES {
        let name = format!("{table}.json");
        let data = match *table {
            "characters" => {
                json!({"42":{"id":"42","name":"synthetic","element":"Ice","path":"Mage","rarity":4,"max_sp":110,"skill_trees":["42001","42002","42003","42004","99001"]}})
            }
            "character_skill_trees" => json!({
                "42001":{"anchor":"Point01","max_level":1},"42002":{"anchor":"Point02","max_level":1},
                "42003":{"anchor":"Point03","max_level":1},"42004":{"anchor":"Point04","max_level":1},
                "99001":{"anchor":"Point01","max_level":5}
            }),
            "character_skills" => {
                json!({"4201":{"params":[[0.2],[0.3]]},"4202":{"params":[[1.25]]},"4203":{"params":[[2]]},"4204":{"params":[[]]}})
            }
            "character_ranks" => json!({"4201":{"level_up_skills":[{"id":"4201","num":2}]}}),
            _ => json!({}),
        };
        let bytes = serde_json::to_vec(&data).unwrap();
        lock["counts"][table] = data.as_object().unwrap().len().into();
        lock["outputs"][&name] = digest(&bytes).into();
        fs::write(dir.path().join(name), bytes).unwrap();
    }
    fs::write(dir.path().join("snapshot.json"), lock.to_string()).unwrap();
    (dir, lock)
}

fn id(s: &str) -> CharacterId {
    CharacterId::try_from(s.to_owned()).unwrap()
}
fn rank(n: u8) -> Eidolon {
    Eidolon::try_from(n).unwrap()
}

#[test]
fn own_tree_rank_clamp_and_independent_skill_rows() {
    let (dir, lock) = builtin();
    let db = Catalog::active(dir.path()).unwrap();
    assert_eq!(db.fingerprint(), lock_id(&lock));
    let mut input = db.skill_inputs(&id("42"), rank(1)).unwrap();
    assert_eq!(input.basic.level, 2);
    assert_eq!(input.basic.params, [0.3]);
    input.basic.params.clear();
    assert_eq!(
        db.skill_inputs(&id("42"), rank(1)).unwrap().basic.params,
        [0.3]
    );
    assert_eq!(
        db.skill_inputs(&id("42"), rank(0)).unwrap().basic.params,
        [0.2]
    );
    assert!(matches!(db.character(&id("43")), Err(Error::Definition)));
    assert!(matches!(
        db.skill_inputs(&id("42"), rank(2)),
        Err(Error::Definition)
    ));
}

#[test]
fn invalid_digest_count_or_expansion_never_used() {
    let (dir, mut lock) = builtin();
    let root = dir.path();
    fs::write(root.join("expansion.json"), "{}").unwrap();
    assert!(matches!(Catalog::active(root),Err(Error::Digest(s)) if s=="expansion.json"));
    lock["counts"]["characters"] = 2.into();
    fs::write(root.join("snapshot.json"), lock.to_string()).unwrap();
    assert!(matches!(Catalog::active(root),Err(Error::Count(s)) if s=="characters.json"));
    fs::write(root.join("characters.json"), "{}").unwrap();
    assert!(matches!(Catalog::active(root),Err(Error::Digest(s)) if s=="characters.json"));
}

#[test]
fn bad_version_is_not_a_path_or_a_fallback() {
    let (dir, _) = builtin();
    let root = dir.path();
    assert!(matches!(
        Catalog::release(root, "../builtin"),
        Err(Error::Fingerprint)
    ));
    let wrong = "d".repeat(64);
    let release = root.join("releases").join(&wrong);
    fs::create_dir_all(&release).unwrap();
    fs::write(release.join("snapshot.json"), r#"{"schema":2}"#).unwrap();
    fs::write(
        root.join("current.json"),
        json!({"active":wrong}).to_string(),
    )
    .unwrap();
    assert!(matches!(Catalog::active(root), Err(Error::Fingerprint)));
}

#[test]
fn vocabulary_matches_legacy_definitions() {
    let defs: Value =
        serde_json::from_str(include_str!("../../../../ui/definitions.json")).unwrap();
    for key in defs["elements"].as_object().unwrap().keys() {
        serde_json::from_value::<star_domain::Element>(json!(key)).unwrap();
    }
    for key in defs["paths"].as_object().unwrap().keys() {
        serde_json::from_value::<star_domain::Path>(json!(key)).unwrap();
    }
    for key in defs["stats"].as_object().unwrap().keys() {
        serde_json::from_value::<star_domain::equipment::Stat>(json!(key)).unwrap();
    }
    for row in defs["slots"].as_array().unwrap() {
        serde_json::from_value::<star_domain::equipment::Slot>(row[1].clone()).unwrap();
    }
    assert!(serde_json::from_value::<star_domain::Element>(json!("Lightning")).is_err());
}

#[test]
#[ignore = "requires STAR_TEST_DATA pointing at an isolated copy of the frozen public tables"]
fn frozen_catalog() {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let original = Catalog::builtin(&root, false).unwrap();
    assert_eq!(
        original.fingerprint(),
        "6e584b6abf8ab7af6d8736ae4fae82ee8e950608653b692c191cb168a977b78e"
    );
    assert_eq!(original.character_count(), 98);
    let expanded = Catalog::builtin(&root, true).unwrap();
    assert_eq!(
        expanded.fingerprint(),
        "d471009540fff4a31843851f66b7ff97c1b1cea11f21bee6757d23c1dbcd1edf"
    );
    assert_eq!(expanded.character_count(), 101);
    let active = Catalog::active(&root).unwrap();
    assert_eq!(
        active.fingerprint(),
        "56ac996a1750fc410e0b374a433a52739657bcd3df2d02160b983f9ae93667f4"
    );
    assert_eq!(active.character_count(), 101);
    assert_eq!(
        Catalog::for_replay(&root, original.fingerprint())
            .unwrap()
            .character_count(),
        98
    );
    assert_eq!(
        Catalog::for_replay(&root, expanded.fingerprint())
            .unwrap()
            .fingerprint(),
        expanded.fingerprint()
    );
    assert!(matches!(
        Catalog::for_replay(&root, &"f".repeat(64)),
        Err(Error::Fingerprint)
    ));
    let equipment = active.equipment();
    assert_eq!(
        (
            equipment.light_cones.len(),
            equipment.relics.len(),
            equipment.sets.len()
        ),
        (174, 806, 65)
    );
    let built = active.inputs(&id("1202"), rank(0)).unwrap();
    assert_eq!(built.traces[2], [5.0]);
    assert_eq!(
        built
            .bonuses
            .get(star_domain::equipment::Stat::AttackAddedRatio),
        0.28
    );
    for cid in [
        "1002", "1105", "1013", "1103", "1106", "1202", "1206", "1110", "1009", "1109", "1003",
        "1101", "1102", "1303", "1204",
    ] {
        let inputs = active.inputs(&id(cid), rank(0)).unwrap();
        assert_eq!(inputs.definition.id.as_str(), cid);
    }
    assert!(active.inputs(&id("1101"), rank(0)).unwrap().traces[0].is_empty());
    for cid in [
        "1002", "1013", "1202", "1105", "1206", "1103", "1106", "1110",
    ] {
        let s = active.skill_inputs(&id(cid), rank(0)).unwrap();
        assert_eq!(
            [s.basic.level, s.skill.level, s.ult.level, s.talent.level],
            [6, 10, 10, 10]
        );
    }
    let s = active.skill_inputs(&id("1204"), rank(6)).unwrap();
    assert_eq!(
        [s.basic.level, s.skill.level, s.ult.level, s.talent.level],
        [7, 12, 12, 12]
    );
    assert_eq!(s.talent.params, [60.0, 0.726, 10.0, 3.0, 0.25, 10.0]);
    assert_eq!(
        active
            .skill_inputs(&id("1202"), rank(6))
            .unwrap()
            .skill
            .params,
        [0.44, 0.55, 3.0, 0.27]
    );
}
