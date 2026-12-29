//! Local release assembly only: never walk the source data root or copy user caches.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use star_infrastructure::{catalog::Catalog, dist, read_archive, sync::pointer};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str =
    "star-pack assemble DATA NEW_DIRECTORY (--backend-only | --dist DIST) | verify DIRECTORY";
const MANIFEST: &str = "star-package.json";
const TABLES: &[&str] = &[
    "character_promotions",
    "character_ranks",
    "character_skill_trees",
    "character_skills",
    "characters",
    "fribbels_set_ids",
    "light_cone_promotions",
    "light_cone_ranks",
    "light_cones",
    "nanoka_relicset",
    "relic_main_affixes",
    "relic_sets",
    "relic_sub_affixes",
    "relics",
    "sets",
];
fn plain(path: &Path) -> Result<fs::Metadata> {
    let m = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("reparse point refused".into());
        }
    }
    if m.is_symlink() {
        return Err("link refused".into());
    }
    Ok(m)
}
fn copy(from: &Path, to: &Path) -> Result<()> {
    let meta = plain(from)?;
    if !meta.is_file() || meta.len() > 128 * 1024 * 1024 || to.try_exists()? {
        return Err("unexpected input or existing destination".into());
    }
    fs::create_dir_all(to.parent().unwrap())?;
    fs::copy(from, to)?;
    Ok(())
}
fn tables(from: &Path, to: &Path, release: bool) -> Result<()> {
    plain(from)?;
    for name in TABLES {
        let file = format!("{name}.json");
        copy(&from.join(&file), &to.join(&file))?;
    }
    for name in [
        "snapshot.json",
        "relic_scoring.fribbels.generated.yaml",
        if release {
            "scoring_profiles.json"
        } else {
            "expansion.json"
        },
    ] {
        copy(&from.join(name), &to.join(name))?;
    }
    Ok(())
}
fn files(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    plain(dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let m = plain(&path)?;
        if m.is_dir() {
            files(base, &path, out)?;
            continue;
        }
        let name = path
            .strip_prefix(base)?
            .to_str()
            .ok_or("non UTF-8 path")?
            .replace('\\', "/");
        if !m.is_file() || m.len() > 128 * 1024 * 1024 || out.len() > 4096 {
            return Err("invalid package content".into());
        }
        out.insert(name, format!("{:x}", Sha256::digest(fs::read(path)?)));
    }
    Ok(())
}
fn index(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    files(root, root, &mut out)?;
    Ok(out)
}
fn bundle_dist(src: &Path, dst: &Path) -> Result<()> {
    let names = index(src)?;
    if !names.contains_key("index.html")
        || !names
            .keys()
            .any(|k| k.starts_with("assets/") && (k.ends_with(".js") || k.ends_with(".mjs")))
    {
        return Err("missing production index or script".into());
    }
    for k in names.keys() {
        if dist::mime(k).is_none() || plain(&src.join(k))?.len() > dist::MAX_BYTES {
            return Err(format!("unapproved dist entry: {k}").into());
        }
    }
    for (k, digest) in &names {
        copy(&src.join(k), &dst.join(k))?;
        let copied = fs::read(dst.join(k))?;
        if copied.len() as u64 > dist::MAX_BYTES
            || format!("{:x}", Sha256::digest(copied)) != *digest
        {
            return Err(format!("dist changed during assembly: {k}").into());
        }
    }
    Ok(())
}
fn metadata(root: &Path) -> Result<Value> {
    let dir = root.join("data");
    let p = pointer(&dir)?;
    let db = Catalog::active(&dir)?;
    let base = Catalog::builtin(&dir, false)?;
    let expanded = Catalog::builtin(&dir, true)?;
    if let Some(prev) = p["previous"].as_str().filter(|v| *v != "builtin") {
        Catalog::release(&dir, prev)?;
    }
    let (archive, hash) = read_archive(&dir)?;
    for wave in archive
        .seasons
        .iter()
        .flat_map(|s| &s.levels)
        .flat_map(|l| &l.nodes)
        .flat_map(|n| &n.waves)
    {
        if wave.ids.is_empty()
            || wave
                .ids
                .iter()
                .any(|id| !archive.monsters.contains_key(id) || !wave.stats.contains_key(id))
        {
            return Err("invalid archive reference".into());
        }
    }
    let mut files = index(root)?;
    files.remove(MANIFEST);
    Ok(
        json!({"schema":1,"contract":"1.0.0-rc.4","frontend":root.join("dist/index.html").is_file(),"pointer":p,"snapshot":db.fingerprint(),"base":base.fingerprint(),"expanded":expanded.fingerprint(),"archive":hash,"files":files}),
    )
}
fn verify(root: &Path) -> Result<Value> {
    let actual = metadata(root)?;
    let expected: Value = serde_json::from_slice(&fs::read(root.join(MANIFEST))?)?;
    if expected != actual {
        return Err("package manifest mismatch".into());
    }
    Ok(
        json!({"files":actual["files"].as_object().unwrap().len(),"frontend":actual["frontend"],"snapshot":actual["snapshot"],"archive":actual["archive"]}),
    )
}
fn assemble(data: &Path, dst: &Path, dist: Option<&Path>) -> Result<Value> {
    if dst.try_exists()? {
        return Err("destination must not exist".into());
    }
    let parent = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let temp = tempfile::tempdir_in(parent)?;
    let root = temp.path().join("package");
    let out = root.join("data");
    let p = pointer(data)?;
    tables(data, &out, false)?;
    for id in ["active", "previous"]
        .into_iter()
        .filter_map(|k| p[k].as_str())
        .filter(|k| *k != "builtin")
    {
        let path = Path::new("releases").join(id);
        plain(&data.join("releases"))?;
        if !out.join(&path).exists() {
            tables(&data.join(&path), &out.join(&path), true)?;
        }
    }
    if data.join("current.json").try_exists()? {
        copy(&data.join("current.json"), &out.join("current.json"))?;
    }
    plain(&data.join("endgame"))?;
    copy(
        &data.join("endgame/endgame.json"),
        &out.join("endgame/endgame.json"),
    )?;
    fs::write(
        root.join("MODEL4-NOTICES.txt"),
        include_bytes!("../../engine/MODEL4-NOTICES.txt"),
    )?;
    let exe = env::current_exe()?;
    for app in ["star-server", "star-cli"] {
        let name = format!("{app}{}", env::consts::EXE_SUFFIX);
        copy(&exe.with_file_name(&name), &root.join(name))?;
    }
    if let Some(dist) = dist {
        bundle_dist(dist, &root.join("dist"))?;
    }
    let doc = metadata(&root)?;
    if p != doc["pointer"] || pointer(data)? != p {
        return Err("active pointer changed".into());
    }
    fs::write(root.join(MANIFEST), serde_json::to_vec_pretty(&doc)?)?;
    let result = verify(&root)?;
    let recovery = temp.path().join("recovery");
    for name in index(&root)?.keys() {
        copy(&root.join(name), &recovery.join(name))?;
    }
    verify(&recovery)?;
    fs::rename(temp.path(), dst)?;
    Ok(result)
}
fn run() -> Result<Value> {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    match args.as_slice() {
        [cmd, dir] if cmd == Path::new("verify") => verify(dir),
        [cmd, data, dst, flag]
            if cmd == Path::new("assemble") && flag == Path::new("--backend-only") =>
        {
            assemble(data, dst, None)
        }
        [cmd, data, dst, flag, dist]
            if cmd == Path::new("assemble") && flag == Path::new("--dist") =>
        {
            assemble(data, dst, Some(dist))
        }
        _ => Err(HELP.into()),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("star-pack: {e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_unapproved_files_and_existing_output() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(assemble(root, root, None).is_err());
        fs::create_dir(root.join("assets")).unwrap();
        for f in ["index.html", "assets/main.js", "secret.py"] {
            fs::write(root.join(f), b"test").unwrap();
        }
        assert!(bundle_dist(root, &root.join("out")).is_err());
    }

    #[test]
    fn rejects_unservable_assets_before_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("dist");
        let out = tmp.path().join("out");
        fs::create_dir_all(src.join("assets")).unwrap();
        fs::write(src.join("index.html"), b"test").unwrap();
        fs::write(src.join("assets/main.mjs"), b"export {}").unwrap();
        let font = src.join("assets/large.woff2");
        fs::File::create(&font)
            .unwrap()
            .set_len(dist::MAX_BYTES + 1)
            .unwrap();
        assert!(bundle_dist(&src, &out).is_err());
        assert!(!out.exists());
        fs::write(font, b"font").unwrap();
        bundle_dist(&src, &out).unwrap();
        assert_eq!(index(&src).unwrap(), index(&out).unwrap());
    }
}
