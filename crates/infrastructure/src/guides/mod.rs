//! Read only the pinned archive-data element. HTML, links and images never enter the runtime.
mod parse;
use crate::catalog::Catalog;
use parse::{children, slot, stat, text, Names};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
const SOURCE: &str = "24d53dc2ed1e4ea7ba4db3374594e4f1aee9b5674b706c271a7757e21de81f4b";
const BAD: &str = "攻略数据不完整或不匹配";
const COMPILED: &str = "008c72fb36b43db322b07d9071b00f507fd2196ccaceeea91ffb20ed319702ef";
type Result<T> = std::result::Result<T, &'static str>;
fn list<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    v[k].as_array().map(Vec::as_slice).ok_or(BAD)
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().filter(|s| !s.is_empty()).ok_or(BAD)
}
fn read(path: &Path) -> Result<Vec<u8>> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let meta = fs::symlink_metadata(path).map_err(|_| "未找到本机攻略文件")?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(BAD);
    }
    let mut bytes = vec![];
    fs::File::open(path)
        .map_err(|_| BAD)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| BAD)?;
    if bytes.len() as u64 != meta.len() {
        return Err(BAD);
    }
    Ok(bytes)
}
fn archive(bytes: &[u8]) -> Result<Value> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|_| BAD)?
        .trim_start_matches('\u{feff}')
        .trim();
    let raw = if raw.starts_with('{') {
        raw
    } else {
        raw.split_once("<script id=\"archive-data\" type=\"application/json\">")
            .and_then(|(_, v)| v.split_once("</script>"))
            .ok_or(BAD)?
            .0
    };
    if format!("{:x}", Sha256::digest(raw)) != SOURCE {
        return Err("攻略原文摘要不符，请使用已核验版本");
    }
    serde_json::from_str(raw).map_err(|_| BAD)
}
fn compile(db: &Catalog, src: &Value) -> Result<Value> {
    let cat = db.reference_index();
    let names = Names::new(cat)?;
    let mut by_name = BTreeMap::new();
    let mut by_source = BTreeMap::new();
    let mut profiles = vec![];
    let mut ids = BTreeSet::new();
    let mut count = 0;
    for (i, c) in list(src, "characters")?.iter().enumerate() {
        let (local, path) = names.character(c)?;
        if !local.iter().all(|id| ids.insert(*id))
            || by_name.insert(string(c, "name")?, i).is_some()
            || by_source.insert(string(c, "id")?, (i, path)).is_some()
        {
            return Err("重复的角色映射");
        }
        let builds = list(c, "builds")?
            .iter()
            .map(|b| {
                names
                    .build(b, path)
                    .inspect_err(|_| eprintln!("攻略角色序号 {i}，养成：{}", b["name"]))
            })
            .collect::<Result<Vec<_>>>()?;
        count += builds.len();
        profiles.push(json!({"ids":local,"name":c["name"],"aliases":c["aliases"],"role":c["role"],"path":path,"element":c["element"],"builds":builds}));
    }
    let mut teams = vec![];
    let mut custom = 0;
    for t in list(src, "teams")? {
        let mut members = vec![];
        for row in list(t, "members")? {
            let &(profile, path) = by_source.get(string(row, "characterId")?).ok_or(BAD)?;
            let c = &profiles[profile];
            if c["name"] != row["name"] {
                return Err(BAD);
            }
            let build = names.build(&row["build"], path).map_err(|e| {
                if e == BAD {
                    "配队养成格式无效"
                } else {
                    e
                }
            })?;
            let idx = list(c, "builds")?.iter().position(|b| *b == build);
            let mut member = json!({"profile":profile,"config":row["configuration"],"build":idx});
            if idx.is_none() {
                custom += 1;
                member["override"] = build;
            }
            members.push(member);
        }
        if members.len() != 4 {
            return Err(BAD);
        }
        let records: Vec<_> = list(t, "extras")?
            .iter()
            .filter(|v| v["tag"] == "details")
            .map(|v| {
                children(v)
                    .iter()
                    .map(text)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect();
        let details: Vec<_> = list(t, "environmentDetails")?.iter().map(text).collect();
        teams.push(json!({"name":t["name"],"tier":t["tier"],"version":t["version"],"notes":t["notes"],"environments":t["environments"],"details":details,"members":members,"records":records}));
    }
    let mut relics = json!({});
    for r in list(src, "relics")? {
        let id = names
            .set(string(r, "name")?, r["type"] == "inner")
            .map_err(|_| "留存套装与目录不符")?;
        let refs = list(r, "characters")?
            .iter()
            .map(|c| by_name.get(string(c, "name")?).copied().ok_or(BAD))
            .collect::<Result<Vec<_>>>()?;
        let mut mains = json!({});
        let mut notes = vec![];
        for p in list(r, "content")?.iter().filter(|p| p["tag"] == "p") {
            let stats = children(p)
                .iter()
                .filter(|t| t["classes"] == "retention-stat")
                .map(|t| stat(&text(t)))
                .collect::<Result<Vec<_>>>()?;
            if stats.is_empty() {
                notes.push(text(p));
            } else {
                mains[slot(&text(&children(p)[0]))?] = json!(stats);
            }
        }
        if !relics[id].is_null() {
            return Err(BAD);
        }
        relics[id] = json!({"name":r["name"],"profiles":refs,"mains":mains,"notes":notes});
    }
    let counts = json!({"characters":profiles.len(),"ids":ids.len(),"builds":count,"teams":teams.len(),"teamOverrides":custom,"relics":relics.as_object().ok_or(BAD)?.len()});
    if (
        profiles.len(),
        ids.len(),
        count,
        teams.len(),
        relics.as_object().ok_or(BAD)?.len(),
    ) != (96, 101, 109, 59, 64)
    {
        return Err("攻略覆盖数量不匹配");
    }
    Ok(
        json!({"schema":1,"release":db.fingerprint(),"source":"HDvatbl2RdJhTitq","digest":SOURCE,"title":src["source"]["title"],"versions":src["source"]["versions"],"tierScope":"仅限同角色的配队比较","counts":counts,"profiles":profiles,"teams":teams,"relics":relics}),
    )
}
pub fn import(db: &Catalog, input: &Path, out: &Path) -> Result<Value> {
    let doc = compile(db, &archive(&read(input)?)?)?;
    let bytes = serde_json::to_vec(&doc).map_err(|_| BAD)?;
    if format!("{:x}", Sha256::digest(&bytes)) != COMPILED {
        return Err("攻略与核验快照不匹配，未写入");
    }
    let dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|_| BAD)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| BAD)?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| BAD)?;
    tmp.persist_noclobber(out)
        .map_err(|_| "攻略输出已存在或不可写")?;
    Ok(
        json!({"counts":doc["counts"],"release":db.fingerprint(),"sha256":format!("{:x}",Sha256::digest(&bytes))}),
    )
}
pub fn location() -> PathBuf {
    std::env::var_os("STAR_GUIDE_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            crate::package_root()
                .unwrap_or_else(|| PathBuf::from("packaging"))
                .join("local-guides/HDvatbl2RdJhTitq.json")
        })
}
pub fn load(db: &Catalog) -> Result<Value> {
    let bytes = read(&location())?;
    if format!("{:x}", Sha256::digest(&bytes)) != COMPILED {
        return Err("攻略文件摘要不符");
    }
    let doc: Value = serde_json::from_slice(&bytes).map_err(|_| BAD)?;
    if doc["release"] != db.fingerprint() || doc["digest"] != SOURCE || doc["schema"] != 1 {
        return Err("攻略与当前数据版本不匹配");
    }
    Ok(doc)
}
#[test]
fn reject_unverified_source() {
    for raw in [
        "{}",
        "<script>alert(1)</script>",
        "<script id=\"archive-data\" type=\"application/json\">{}</script>",
    ] {
        assert!(archive(raw.as_bytes()).is_err());
    }
}
