use std::{fs, process::Command};
#[test]
fn data_commands_never_overwrite_existing_outputs() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("expansion.json");
    fs::write(&file, b"keep").unwrap();
    for args in [
        vec!["data", "import", ".", "--output", ".", "--cache", "."],
        vec!["data", "expand", "--data", ".", "--cache", "."],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_star-cli"))
            .args(args)
            .env("PATH", "")
            .current_dir(tmp.path())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(fs::read(&file).unwrap(), b"keep");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}

#[test]
#[ignore = "requires isolated STAR_TEST_DATA"]
fn releases_without_runtime_or_network() {
    use serde_json::{json, Value};
    let src = std::path::PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let p = star_infrastructure::sync::pointer(&src).unwrap();
    let active = p["active"].as_str().unwrap();
    for dir in [
        std::path::PathBuf::new(),
        std::path::PathBuf::from("releases").join(active),
    ] {
        let from = src.join(&dir);
        let to = root.join(dir);
        fs::create_dir_all(&to).unwrap();
        let manifest: Value =
            serde_json::from_slice(&fs::read(from.join("snapshot.json")).unwrap()).unwrap();
        for file in manifest["outputs"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .chain(["snapshot.json"])
        {
            fs::copy(from.join(file), to.join(file)).unwrap();
        }
    }
    fs::copy(src.join("expansion.json"), root.join("expansion.json")).unwrap();
    let cmd = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_star-cli"))
            .env("PATH", "")
            .env("STAR_DATA_DIR", root)
            .current_dir(root)
            .arg("data")
            .args(args)
            .output()
            .unwrap()
    };
    let ok = |args: &[&str]| {
        let r = cmd(args);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        serde_json::from_slice::<Value>(&r.stdout).unwrap()
    };
    assert_eq!(ok(&["status"])["active"], "builtin");
    assert_eq!(cmd(&["rollback"]).status.code(), Some(2));
    for action in ["check", "stage", "update"] {
        let output = cmd(&[
            action, "--source", ".", "--cache", ".", "--nanoka", "custom",
        ]);
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("未知 Nanoka 渠道"));
    }
    assert_eq!(ok(&["apply", active]), p);
    assert_eq!(ok(&["status"])["profiles"], 101);
    assert_eq!(
        ok(&["rollback"]),
        json!({"active":"builtin","previous":active})
    );
}
