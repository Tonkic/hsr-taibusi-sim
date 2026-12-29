use serde_json::{json, Value};
use star_application::{
    classic::{self, Scenario},
    equipment::build,
};
use star_infrastructure::catalog::Catalog;
use std::{env, fs, io::Write, path::Path, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP:&str="star-cli check | panel ID [--level N] | run SCENARIO [--seed N] [--runs 1..10000] [--save FILE] [--json] | verify REPLAY | calibrate SCENARIO OBSERVATIONS";
const DATA_HELP:&str="star-cli data status | check/stage/update [--source DIR] [--cache DIR] [--nanoka live|latest|playsage] | apply VERSION | rollback | import SOURCE [--cache DIR] [--output DIR] | expand [--data DIR] [--cache DIR]";
const GUIDE_HELP: &str = "star-cli guides import ARCHIVE NEW_FILE | guides list";
fn data(root: &Path, args: &[String]) -> Result<Value> {
    use star_infrastructure::sync;
    match args {
        [cmd] if cmd == "status" => return Ok(sync::status(root, false)?),
        [cmd, target] if cmd == "apply" => {
            return Ok(sync::switch(root, &sync::pointer(root)?, target)?)
        }
        [cmd] if cmd == "rollback" => {
            let p = sync::pointer(root)?;
            return Ok(sync::switch(
                root,
                &p,
                p["previous"].as_str().ok_or("No previous version")?,
            )?);
        }
        _ => (),
    }
    let mut args = args.iter();
    let action = args.next().ok_or(DATA_HELP)?;
    if matches!(action.as_str(), "check" | "stage" | "update") {
        let default_source = sync::playsage_root(root);
        let mut source = default_source.as_path();
        let mut cache = None;
        let mut channel = "live";
        while let Some(flag) = args.next() {
            let value = args.next().ok_or(DATA_HELP)?;
            match flag.as_str() {
                "--source" => source = Path::new(value),
                "--cache" => cache = Some(Path::new(value)),
                "--nanoka" | "--channel" => channel = value,
                _ => return Err(DATA_HELP.into()),
            }
        }
        return Ok(sync::synchronize(root, action, source, channel, cache)?);
    }
    let source = if action == "import" {
        Some(Path::new(args.next().ok_or(DATA_HELP)?))
    } else if action == "expand" {
        None
    } else {
        return Err(DATA_HELP.into());
    };
    let mut output = root;
    let mut cache = None;
    while let Some(flag) = args.next() {
        let value = Path::new(args.next().ok_or(DATA_HELP)?);
        match flag.as_str() {
            "--cache" => cache = Some(value),
            "--output" if source.is_some() => output = value,
            "--data" if source.is_none() => output = value,
            _ => return Err(DATA_HELP.into()),
        }
    }
    if let Some(source) = source {
        Ok(star_infrastructure::sync::import(source, cache, output)?)
    } else {
        Ok(star_infrastructure::sync::expand(output, cache)?)
    }
}
fn read(name: &str) -> Result<Value> {
    let raw = fs::read(name)?;
    Ok(serde_json::from_slice(
        raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw),
    )?)
}
fn human(result: &mut Value) {
    for e in result
        .as_object_mut()
        .unwrap()
        .remove("events")
        .unwrap()
        .as_array()
        .unwrap()
    {
        let hit = if e["hit"].is_null() {
            String::new()
        } else {
            format!(
                "  hit={}/{}{}",
                e["hit"],
                e["hit_count"],
                if e["crit"] == true { " crit" } else { "" }
            )
        };
        println!(
            "{:8.3}  {:>5}  {:<12} {:6} {:9.2}  SP={}{}",
            e["av"].as_f64().unwrap(),
            e["actor"].as_str().unwrap(),
            e["kind"].as_str().unwrap(),
            e["action"].as_str().unwrap_or(""),
            e["amount"].as_f64().unwrap_or_default(),
            e["sp"],
            hit
        );
    }
    for m in result["team"].as_object_mut().unwrap().values_mut() {
        let mut panel = m.as_object_mut().unwrap().remove("panel").unwrap();
        m["warnings"] = panel["warnings"].take();
    }
}
fn run(db: &Catalog, file: &str, options: &[String]) -> Result<Value> {
    let mut q = read(file)?;
    if !q.is_object() || q.get("scenario").is_some() {
        return Err("Expected a scenario object; use verify for saved replays".into());
    }
    let mut runs = 1u64;
    let mut save = None;
    let mut full = false;
    let mut args = options.iter();
    while let Some(k) = args.next() {
        match k.as_str() {
            "--json" => full = true,
            "--save" => save = Some(args.next().ok_or(HELP)?),
            "--runs" => runs = args.next().ok_or(HELP)?.parse()?,
            "--seed" => q["seed"] = json!(args.next().ok_or(HELP)?.parse::<u64>()?),
            _ => return Err(HELP.into()),
        }
    }
    if q.get("seed").is_none() {
        q["seed"] = json!(0);
    }
    if runs != 1 {
        if save.is_some() {
            return Err("--save requires a single run".into());
        }
        return Ok(Scenario::parse(db, &q)?.batch(runs)?);
    }
    let mut replay = classic::execute(db, &q, false)?;
    if let Some(path) = save {
        let bytes = serde_json::to_vec_pretty(&replay)?;
        let mut stream = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        stream.write_all(&bytes)?;
        stream.flush()?;
    }
    let mut result = replay["result"].take();
    if !full {
        human(&mut result);
    }
    Ok(result)
}
fn command(root: &Path, args: &[String]) -> Result<Value> {
    if let [cmd, rest @ ..] = args {
        if cmd == "data" {
            return data(root, rest);
        }
    }
    if let [cmd, name] = args {
        if cmd == "verify" {
            let q = read(name)?;
            if q.get("scenario").is_none() {
                return Err("Expected replay".into());
            }
            let db = Catalog::for_replay(root, q["snapshot"].as_str().ok_or("Missing snapshot")?)?;
            return Ok(classic::verify(&db, &q)?);
        }
    }
    let db = Catalog::active(root)?;
    match args {
        [cmd, op, input, output] if cmd == "guides" && op == "import" => Ok(
            star_infrastructure::guides::import(&db, Path::new(input), Path::new(output))?,
        ),
        [cmd, op] if cmd == "guides" && op == "list" => Ok(star_infrastructure::guides::load(&db)?),
        [cmd] if cmd == "check" => {
            let m = db.manifest();
            let version = if m["schema"] == 1 {
                "builtin"
            } else {
                db.fingerprint()
            };
            Ok(
                json!({"version":version,"snapshot":m["updated_at"],"expansion":m["expansion"],"sources":m["sources"],"counts":m["counts"],"kits":["1002","1105"]}),
            )
        }
        [cmd, id, opts @ ..] if cmd == "panel" => {
            let level = match opts {
                [] => 80,
                [flag, n] if flag == "--level" => n.parse::<u8>()?,
                _ => return Err(HELP.into()),
            };
            Ok(build::compile(&db, &json!({"id":id,"level":level}))
                .map_err(|e| format!("Invalid build: {e:?}"))?
                .view)
        }
        [cmd, file, options @ ..] if cmd == "run" => run(&db, file, options),
        [cmd, file, obs] if cmd == "calibrate" => Ok(classic::calibrate(
            &db,
            &read(file)?,
            &read(obs)?,
            Catalog::json_digest,
        )?),
        _ => Err(HELP.into()),
    }
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        println!("{HELP}\n{DATA_HELP}\n{GUIDE_HELP}");
        return ExitCode::SUCCESS;
    }
    let root = star_infrastructure::data_root();
    match command(&root, &args) {
        Ok(v) => {
            println!("{v:#}");
            ExitCode::from(u8::from(v["failed"].as_u64().unwrap_or(0) > 0))
        }
        Err(e) => {
            eprintln!("star-cli: {e}");
            ExitCode::from(2)
        }
    }
}
