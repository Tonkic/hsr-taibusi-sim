use serde_json::{json, Value};
use std::{env, fs, process::Command};
#[test]
#[ignore = "requires frozen STAR_TEST_DATA"]
fn external_cli() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut bom = vec![239, 187, 191];
    bom.extend_from_slice(include_bytes!("../../../examples/duo.json"));
    fs::write(dir.join("input.json"), bom).unwrap();
    let mut obs: Value =
        serde_json::from_str(include_str!("../../../examples/duo.synthetic.json")).unwrap();
    let run = |args: &[&str], code: i32| {
        let out = Command::new(env!("CARGO_BIN_EXE_star-cli"))
            .args(args)
            .env("STAR_DATA_DIR", env::var_os("STAR_TEST_DATA").unwrap())
            .env("PATH", "")
            .current_dir(dir)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if code == 2 {
            Value::Null
        } else {
            serde_json::from_slice(&out.stdout).unwrap()
        }
    };
    assert_eq!(run(&["check"], 0)["kits"], json!(["1002", "1105"]));
    assert_eq!(run(&["panel", "1002", "--level", "20"], 0)["level"], 20);
    let cmd = [
        "run",
        "input.json",
        "--json",
        "--seed",
        "19",
        "--save",
        "saved.json",
    ];
    assert_eq!(run(&cmd, 0)["seed"], 19);
    let path = dir.join("saved.json");
    let bytes = fs::read(&path).unwrap();
    run(&cmd, 2);
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(run(&["verify", "saved.json"], 0)["verified"], true);
    run(&["run", "saved.json"], 2);
    assert_eq!(
        run(&["run", "input.json", "--runs", "100"], 0)["mean_damage"],
        54051.34741735199
    );
    run(
        &["run", "input.json", "--runs", "2", "--save", "invalid.json"],
        2,
    );
    assert!(!dir.join("invalid.json").exists());
    let cal = ["calibrate", "input.json", "checks.json"];
    for code in [0, 1] {
        fs::write(dir.join("checks.json"), obs.to_string()).unwrap();
        assert_eq!(run(&cal, code)["failed"], code);
        obs["checks"][0]["observed"] = json!(0);
    }
    run(&["calibrate", "input.json", "input.json"], 2);
}

#[test]
#[ignore = "requires STAR_TEST_GUIDE_ARCHIVE and frozen STAR_TEST_DATA"]
fn offline_guide_import_is_exclusive_and_verified() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("book.json");
    let source = env::var("STAR_TEST_GUIDE_ARCHIVE").unwrap();
    let run = |args: &[&str], code| {
        let output = Command::new(env!("CARGO_BIN_EXE_star-cli"))
            .arg("guides")
            .args(args)
            .current_dir(tmp.path())
            .env("STAR_GUIDE_FILE", &file)
            .env("STAR_OFFLINE", "1")
            .env("STAR_DATA_DIR", env::var_os("STAR_TEST_DATA").unwrap())
            .env("PATH", "")
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };
    run(&["list"], 2);
    fs::write(tmp.path().join("bad.json"), b"{}").unwrap();
    run(&["import", "bad.json", "book.json"], 2);
    assert!(!file.exists());
    let import = ["import", source.as_str(), "book.json"];
    run(&import, 0);
    let bytes = fs::read(&file).unwrap();
    run(&import, 2);
    assert_eq!(fs::read(&file).unwrap(), bytes);
    let listed: Value = serde_json::from_slice(&run(&["list"], 0)).unwrap();
    assert_eq!(listed, serde_json::from_slice::<Value>(&bytes).unwrap());
    assert_eq!(listed["counts"]["builds"], 109);
    fs::write(&file, [bytes.as_slice(), b" "].concat()).unwrap();
    run(&["list"], 2);
}
