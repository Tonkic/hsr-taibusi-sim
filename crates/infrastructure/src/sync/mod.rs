//! Explicit data operations only. Application startup and local readers never fetch data.
mod artwork;
mod candidate;
mod center;
mod dossier;
mod endgame;
mod icons;
mod pinned;
mod profiles;
mod sources;
pub use center::{playsage_root, synchronize, Center};
mod release;
pub mod stock;
pub use release::{pointer, status, switch};
#[cfg(test)]
mod tests;
use crate::catalog::{
    fingerprint::{digest, float},
    Catalog, YAML,
};
pub use pinned::{expand, import};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tempfile::NamedTempFile;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("本地文件操作失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("数据格式错误: {0}")]
    Json(#[from] serde_json::Error),
    #[error("快照验证失败: {0}")]
    Catalog(#[from] crate::catalog::Error),
    #[error("{0}")]
    Invalid(&'static str),
    #[error("{0}")]
    Business(String),
    #[error("下载失败或响应过大")]
    Network,
}
use Error::Invalid;
type Result<T> = std::result::Result<T, Error>;
const MAX: u64 = 64 * 1024 * 1024;
fn read(file: &Path, max: u64) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let f = fs::File::open(file)?;
    if !f.metadata()?.is_file() {
        return Err(Invalid("需要普通文件"));
    }
    f.take(max + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > max {
        return Err(Invalid("文件超过限制"));
    }
    Ok(buf)
}
fn object(v: &Value) -> Result<&Map<String, Value>> {
    v.as_object().ok_or(Invalid("数据应为对象"))
}
fn list(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or(Invalid("数据应为数组"))
}
fn text(v: &Value) -> Result<&str> {
    v.as_str().ok_or(Invalid("数据应为字符串"))
}
fn checked(raw: Vec<u8>, expected: &str) -> Result<Vec<u8>> {
    if digest(&raw) != expected {
        return Err(Invalid("SHA-256 mismatch"));
    }
    Ok(raw)
}
fn write(file: &Path, raw: &[u8], replace: bool) -> Result<()> {
    let dir = file.parent().ok_or(Invalid("缺少目标目录"))?;
    fs::create_dir_all(dir)?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(raw)?;
    tmp.as_file().sync_all()?;
    if replace {
        tmp.persist(file)
    } else {
        tmp.persist_noclobber(file)
    }
    .map_err(|e| e.error)?;
    Ok(())
}
fn encode(v: &Value) -> Vec<u8> {
    fn emit(v: &Value, out: &mut String) {
        match v {
            Value::Object(o) => {
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&serde_json::to_string(k).unwrap());
                    out.push(':');
                    emit(v, out);
                }
                out.push('}');
            }
            Value::Array(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    emit(v, out);
                }
                out.push(']');
            }
            Value::Number(n) if n.is_f64() => float(n.as_f64().unwrap(), out),
            _ => out.push_str(&v.to_string()),
        }
    }
    let mut out = String::new();
    emit(v, &mut out);
    out.push('\n');
    out.into_bytes()
}
fn compact(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(compact),
        Value::Object(o) => {
            o.retain(|k, _| {
                !matches!(
                    k.as_str(),
                    "desc"
                        | "simple_desc"
                        | "icon"
                        | "portrait"
                        | "preview"
                        | "materials"
                        | "descriptions_zh"
                        | "raw_zh"
                        | "rendered_zh"
                )
            });
            o.values_mut().for_each(compact);
        }
        _ => (),
    }
}
fn online() -> Result<()> {
    if std::env::var_os("STAR_OFFLINE").is_some_and(|v| v == "1") {
        Err(Error::Network)
    } else {
        Ok(())
    }
}
trait Fetch {
    fn before_sources(&self) -> Result<()> {
        self.checkpoint()
    }
    fn checkpoint(&self) -> Result<()> {
        Ok(())
    }
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>>;
    fn directory(&self, _enemy: bool, _page: usize) -> Result<Value> {
        Err(Error::Network)
    }
}
struct Controlled<'a>(Http, &'a dyn Fn() -> bool);
impl Fetch for Controlled<'_> {
    fn before_sources(&self) -> Result<()> {
        self.checkpoint()?;
        online()
    }
    fn checkpoint(&self) -> Result<()> {
        if self.1() {
            Err(Error::Network)
        } else {
            Ok(())
        }
    }
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        self.checkpoint()?;
        let bytes = self.0.get(url, limit)?;
        self.checkpoint()?;
        Ok(bytes)
    }
    fn directory(&self, enemy: bool, page: usize) -> Result<Value> {
        self.checkpoint()?;
        self.0.directory(enemy, page)
    }
}
struct Http(ureq::Agent);
impl Http {
    fn new() -> Self {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        Self(
            ureq::Agent::config_builder()
                .tls_config(tls)
                .proxy(None)
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(20)))
                .user_agent("StarRail-Lab/1")
                .build()
                .into(),
        )
    }
}
impl Fetch for Http {
    fn before_sources(&self) -> Result<()> {
        online()
    }
    fn directory(&self, enemy: bool, page: usize) -> Result<Value> {
        online()?;
        let payload = json!({"filters":[],"menu_id":if enemy{"112"}else{"104"},"page_num":page,"page_size":30,"use_es":true});
        let mut response = self
            .0
            .post("https://sg-act-public-api.hoyolab.com/hoyowiki/hsr/wapi/get_entry_page_list")
            .header("x-rpc-language", "zh-cn")
            .header("x-rpc-wiki_app", "hsr")
            .header("Content-Type", "application/json")
            .send(encode(&payload).as_slice())
            .map_err(|_| Error::Network)?;
        if response.status() != 200 {
            return Err(Error::Network);
        }
        let raw = response
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Network)?;
        Ok(serde_json::from_slice::<Value>(&raw)?["data"].take())
    }
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        online()?;
        let host = url
            .strip_prefix("https://")
            .and_then(|x| x.split_once('/'))
            .map(|x| x.0);
        if !matches!(
            host,
            Some(
                "raw.githubusercontent.com"
                    | "cdn.jsdelivr.net"
                    | "static.nanoka.cc"
                    | "api.github.com"
            )
        ) && !release::avatar_url(url)
        {
            return Err(Invalid("未知数据来源"));
        }
        let mut r = self.0.get(url).call().map_err(|_| Error::Network)?;
        if r.status() != 200 {
            return Err(Error::Network);
        }
        r.body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|_| Error::Network)
    }
}
fn star(get: &dyn Fetch, rev: &str, path: &str) -> Result<Vec<u8>> {
    get.get(
        &format!("https://raw.githubusercontent.com/Mar-7th/StarRailRes/{rev}/{path}"),
        MAX,
    )
    .or_else(|_| {
        get.get(
            &format!("https://cdn.jsdelivr.net/gh/Mar-7th/StarRailRes@{rev}/{path}"),
            MAX,
        )
    })
}
fn nanoka(raw: &[u8]) -> Result<Value> {
    let rows: Value = serde_json::from_slice(raw)?;
    let mut params = json!({});
    for (id, row) in object(&rows)? {
        let tiers = object(&row["set"])?;
        if id.len() != 3
            || !id.bytes().all(|b| b.is_ascii_digit())
            || !matches!(id.as_bytes()[0], b'1' | b'3')
            || tiers.len() != if id.starts_with('1') { 2 } else { 1 }
            || !tiers.contains_key("2")
            || id.starts_with('1') && !tiers.contains_key("4")
        {
            return Err(Invalid("Nanoka 套装层级不兼容"));
        }
        for (tier, r) in tiers {
            let p = list(&r["ParamList"])?;
            if p.iter().any(|v| !v.is_number()) {
                return Err(Invalid("Nanoka 套装参数无效"));
            }
            params[id][tier] = json!(p);
        }
    }
    if params["102"]["4"].as_array().is_none_or(|v| v.len() < 2) {
        return Err(Invalid("Nanoka 缺少快枪手四件套参数"));
    }
    Ok(params)
}
