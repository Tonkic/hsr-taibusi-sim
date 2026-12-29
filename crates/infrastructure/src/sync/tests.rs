use super::*;
#[test]
fn invalid_sources_and_no_overwrite() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path();
    let dst = path.join("expansion.json");
    write(&dst, b"original", false).unwrap();
    assert!(write(&dst, b"replaced", false).is_err());
    assert!(matches!(import(path, Some(path), path), Err(Invalid(_))));
    assert!(matches!(expand(path, Some(path)), Err(Invalid(_))));
    assert_eq!(fs::read(dst).unwrap(), b"original");
    assert!(checked(b"bad".to_vec(), &digest(b"good")).is_err());
    let mut doc = json!({"102":{"set":{"2":{"ParamList":[0.12]},"4":{"ParamList":[0.06,0.1]}}}});
    assert_eq!(nanoka(&encode(&doc)).unwrap()["102"]["4"][1], 0.1);
    doc["102"]["set"]["4"]["ParamList"][1] = true.into();
    assert!(nanoka(&encode(&doc)).is_err());
    assert!(Http::new()
        .get("https://example.invalid/not-allowed", 1)
        .is_err());
}
#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn frozen_bytes_roundtrip() {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let lock = read(&root.join("snapshot.json"), MAX).unwrap();
    let mut manifest: Value = serde_json::from_slice(&lock).unwrap();
    let mut t = json!({});
    for (file, hash) in object(&manifest["outputs"]).unwrap() {
        if let Some(k) = file.strip_suffix(".json") {
            let raw = read(&root.join(file), MAX).unwrap();
            t[k] = serde_json::from_slice(&raw).unwrap();
            assert_eq!(digest(&encode(&t[k])), *hash, "{file}");
        }
    }
    pinned::references(&t).unwrap();
    let out = tempfile::tempdir().unwrap();
    pinned::payload(
        out.path(),
        &t,
        &read(&root.join(YAML), MAX).unwrap(),
        &mut manifest,
    )
    .unwrap();
    assert_eq!(
        digest(&read(&out.path().join("snapshot.json"), MAX).unwrap()),
        digest(&lock)
    );
    let delta: Value =
        serde_json::from_slice(&read(&root.join("expansion.json"), MAX).unwrap()).unwrap();
    assert_eq!(digest(&encode(&delta)), crate::catalog::EXPANSION);
    assert!(expand(out.path(), Some(out.path())).is_err());
    assert!(!out.path().join("expansion.json").exists());
    t["characters"]["1002"]["skills"][0] = json!("missing");
    assert!(pinned::references(&t).is_err());
}

fn isolated() -> tempfile::TempDir {
    let root = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let tmp = tempfile::tempdir().unwrap();
    let p = pointer(&root).unwrap();
    for id in ["builtin", text(&p["active"]).unwrap()] {
        let src = release::dir(&root, id);
        let dst = release::dir(tmp.path(), id);
        fs::create_dir_all(&dst).unwrap();
        let db = release::open(&root, id).unwrap();
        for k in object(&db.manifest()["outputs"])
            .unwrap()
            .keys()
            .map(String::as_str)
            .chain(["snapshot.json"])
        {
            fs::copy(src.join(k), dst.join(k)).unwrap();
        }
    }
    for k in ["current.json", "expansion.json"] {
        fs::copy(root.join(k), tmp.path().join(k)).unwrap();
    }
    tmp
}
#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn local_switch_and_interrupted_writer() {
    let tmp = isolated();
    let root = tmp.path();
    let p = pointer(root).unwrap();
    let id = text(&p["active"]).unwrap();
    let state = status(root, true).unwrap();
    assert_eq!(state["profiles"], 101);
    assert_eq!(state["coverage"]["missing"], json!(["135"]));
    let guard = root.join(".switch.lock");
    fs::write(&guard, b"interrupted").unwrap();
    assert!(switch(root, &p, "builtin").is_err());
    assert_eq!(fs::read(&guard).unwrap(), b"interrupted");
    fs::remove_file(&guard).unwrap();
    let changed = std::thread::scope(|s| {
        let a = s.spawn(|| switch(root, &p, "builtin"));
        let b = s.spawn(|| switch(root, &p, "builtin"));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(changed.iter().filter(|x| x.is_ok()).count(), 1);
    let q = pointer(root).unwrap();
    assert_eq!(q, json!({"active":"builtin","previous":id}));
    assert!(switch(root, &p, "builtin").is_err());
    assert!(!guard.exists());
    assert_eq!(switch(root, &q, id).unwrap(), p);
    fs::write(root.join("characters.json"), b"{}").unwrap();
    assert!(switch(root, &p, "builtin").is_err());
    assert_eq!(pointer(root).unwrap(), p);
}
#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn private_export_guards() {
    let tmp = isolated();
    let root = tmp.path();
    let db = Catalog::active(root).unwrap();
    let version = db.fingerprint();
    let folder = root.join("imports");
    fs::create_dir(&folder).unwrap();
    let exports = stock::Exports::isolated(root);
    let file = folder.join("archive_output-2026-09-30T19-35-37.json");
    let cone = json!({"id":"20000","level":80,"lock":true,"equipped":true});
    let doc = json!({"source":"reliquary_archiver","version":4,"metadata":"PRIVATE","light_cones":[cone]});
    fs::write(&file, encode(&doc)).unwrap();
    fs::write(
        folder.join("archive_output-2025-02-30T10-00-00.json"),
        b"{}",
    )
    .unwrap();
    fs::write(folder.join("private.json"), b"{}").unwrap();
    let items = exports.list();
    assert_eq!(list(&items["files"]).unwrap().len(), 1);
    assert!(!items.to_string().contains("archive_output-"));
    let key = text(&items["files"][0]["key"]).unwrap();
    let v = exports.preview(&db, version, key).unwrap();
    assert!(!v.to_string().contains("PRIVATE"));
    assert_eq!(v["stock"]["cones"][0]["unidentified_owner"], true);
    assert!(exports.preview(&db, version, "../private.json").is_err());
    fs::write(&file, b"bad").unwrap();
    assert!(exports.preview(&db, version, key).is_err());
    fs::hard_link(&file, folder.join("link.json")).unwrap();
    assert_eq!(exports.list()["files"], json!([]));
    fs::remove_file(folder.join("link.json")).unwrap();
    fs::File::create(&file)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    assert_eq!(exports.list()["files"], json!([]));
    fs::write(
        folder.join("light_cones-2026-12-29T02-44-15.json"),
        encode(&json!({"light_cones":[cone]})),
    )
    .unwrap();
    let items = exports.list();
    let key = text(&items["files"][0]["key"]).unwrap();
    assert_eq!(
        exports.preview(&db, version, key).unwrap()["stock"]["cones_only"],
        true
    );
}

struct Fixture(std::collections::BTreeMap<String, Vec<u8>>);
impl Fetch for Fixture {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        self.0
            .get(url)
            .filter(|x| x.len() as u64 <= limit)
            .cloned()
            .ok_or(Error::Network)
    }
}
#[test]
fn checked_tree_and_cache() {
    let mut get = Fixture(Default::default());
    let id = "a".repeat(40);
    let repo = sources::STAR;
    let h = json!({"repository":repo,"sha":id,"tree":id});
    let url = format!("https://api.github.com/repos/{repo}/git/trees/{id}?recursive=1");
    let blob = "ce013625030ba8dba906f756967f9e9ca394464a";
    for truncated in [true, false] {
        get.0.insert(url.clone(),encode(&json!({"truncated":truncated,"sha":id,"tree":[{"path":"a.txt","type":"blob","sha":blob}]})));
        assert_eq!(sources::tree(&get, &h).is_err(), truncated);
    }
    let tmp = tempfile::tempdir().unwrap();
    let cache = Some(tmp.path());
    get.0.insert(
        format!("https://raw.githubusercontent.com/{repo}/{id}/a.txt"),
        b"hello\n".to_vec(),
    );
    assert_eq!(
        sources::blob(&get, &h, "a.txt", blob, cache).unwrap(),
        b"hello\n"
    );
    fs::write(tmp.path().join(blob), b"bad").unwrap();
    assert!(sources::blob(&get, &h, "a.txt", blob, cache).is_err());
    for (version, ok) in [("4.8", true), ("../4", false), ("4.9", false)] {
        get.0.insert(
            "https://static.nanoka.cc/manifest.json".into(),
            encode(&json!({"hsr":{"live":version,"latest":"4.8","available":["4.8"]}})),
        );
        assert_eq!(sources::versions(&get).is_ok(), ok);
    }
}
#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn check_stage_publish_revert() {
    let tmp = isolated();
    let root = tmp.path();
    let mut get = Fixture(Default::default());
    let db = Catalog::active(root).unwrap();
    let active = db.fingerprint();
    let dir = release::dir(root, active);
    let mut center = Center::new(root);
    center.source = root.join("source");
    let p = pointer(root).unwrap();
    let state = center.process("/data/status", &json!({}), &get).unwrap();
    if let Some(path) = std::env::var_os("STAR_TEST_STATUS") {
        let expected: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(state, expected);
    }
    for body in [
        json!([]),
        json!({"source":".."}),
        json!({"active":active,"channel":"live","url":"bad"}),
    ] {
        assert!(center.process("/data/check", &body, &get).is_err());
    }
    let source = center.source.clone();
    let base = source.join("data/hsr/relic_database");
    let mut files = json!({});
    let mut nano = json!({});
    let t = db.raw(&dir).unwrap();
    for (id, tiers) in object(&t["nanoka_relicset"]).unwrap() {
        for (level, x) in object(tiers).unwrap() {
            nano[id]["set"][level] = json!({"ParamList":x});
        }
    }
    let mut upstream = db.manifest()["sources"].clone();
    upstream["nanoka"]["sha256"] = digest(&encode(&nano)).into();
    for name in [
        "catalog.json",
        "character_promotions.json",
        "fribbels_set_ids.json",
        "nanoka_relicset.json",
        "relic_main_affixes.json",
        "relic_sub_affixes.json",
        "relic_sets.json",
        "relics.json",
        YAML,
    ] {
        let raw = match name {
            "catalog.json" => encode(&json!({"sources":upstream,"sets":t["sets"]})),
            "nanoka_relicset.json" => encode(&nano),
            _ => fs::read(dir.join(name)).unwrap(),
        };
        files[name] = digest(&raw).into();
        let path = if name == YAML {
            source.join("game_packs/hsr/relic_scoring").join(name)
        } else {
            base.join(name)
        };
        write(&path, &raw, false).unwrap();
    }
    write(
        &base.join("manifest.json"),
        &encode(&json!({"files":files,"sources":upstream,"updated_at":"fixture"})),
        false,
    )
    .unwrap();
    for name in [
        "scoring.py",
        "config.py",
        "fribbels.py",
        "constants.py",
        "evaluator.py",
        "reliquary.py",
    ] {
        write(
            &source.join("src/playsage_hsr_relics").join(name),
            b"never execute",
            false,
        )
        .unwrap();
    }
    let check = json!({"active":active,"channel":"playsage"});
    let failed = center.process("/data/check", &check, &get).unwrap();
    assert!(failed["ticket"].is_null());
    assert_eq!(object(&failed["errors"]).unwrap().len(), 2);
    for key in ["starrailres", "fribbels"] {
        let h = &upstream[key];
        get.0.insert(format!("https://api.github.com/repos/{}/commits/HEAD",text(&h["repository"]).unwrap()),encode(&json!({"sha":h["sha"],"commit":{"tree":{"sha":h["tree"]},"committer":{"date":h["commit_time"]}}})));
    }
    let checked =
        |c: &mut Center| c.process("/data/check", &check, &get).unwrap()["ticket"].clone();
    let old = checked(&mut center);
    let ticket = checked(&mut center);
    assert_ne!(old, ticket);
    let stage = |c: &mut Center, t: &Value| {
        c.process("/data/stage", &json!({"active":active,"ticket":t}), &get)
    };
    assert!(stage(&mut center, &old).is_err());
    let diff = stage(&mut center, &ticket).unwrap();
    assert_eq!(diff["algorithm_code_imported"], false);
    assert_eq!(pointer(root).unwrap(), p);
    let target = &diff["candidate"];
    assert_ne!(target, active);
    let mut apply = json!({"active":active,"ticket":ticket,"target":target,"confirm":true});
    for (k, v) in [
        ("confirm", json!(1)),
        ("confirm", false.into()),
        ("target", json!("builtin")),
    ] {
        let mut bad = apply.clone();
        bad[k] = v;
        assert!(center.process("/data/apply", &bad, &get).is_err());
    }
    assert_eq!(
        center.process("/data/apply", &apply, &get).unwrap()["active"],
        *target
    );
    assert!(center.process("/data/apply", &apply, &get).is_err());
    let same = center
        .process(
            "/data/check",
            &json!({"active":target,"channel":"playsage"}),
            &get,
        )
        .unwrap();
    assert!(same["ticket"].is_null());
    assert_eq!(same["changed"], json!([]));
    apply = json!({"active":target,"target":"builtin","confirm":true});
    assert!(center.process("/data/rollback", &apply, &get).is_err());
    apply["target"] = active.into();
    assert_eq!(
        center.process("/data/rollback", &apply, &get).unwrap()["active"],
        active
    );
}

#[test]
fn cancelled_jobs_cannot_publish_or_open_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut c = Center::new(root);
    for name in [
        "check",
        "stage",
        "apply",
        "rollback",
        "endgame",
        "enemy-icons",
        "avatars",
        "dossier",
        "cones",
    ] {
        assert!(matches!(
            c.controlled(&format!("/data/{name}"), &json!({}), &|| true),
            Err(Error::Network)
        ));
    }
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}
