//! Explicit, read-only export discovery. Never resolve a request field as a path.
use super::*;
use chrono::NaiveDateTime;
use std::{path::PathBuf, time::UNIX_EPOCH};
const LIMIT: u64 = 8 * 1024 * 1024;
const GONE: &str = "导出文件已变化或不存在，请重新查找。";
const BAD: &str = "导出未完成或无法解析，请重新查找。";
fn filename(name: &str) -> Option<(String, &'static str)> {
    let name = name.to_ascii_lowercase();
    let stem = name.strip_suffix(".json")?;
    if !stem.is_ascii() || stem.len() < 19 {
        return None;
    }
    let (prefix, time) = stem.split_at(stem.len() - 19);
    let source = match prefix {
        "archive_output-" => "Reliquary",
        "light_cones-" => "光锥清单",
        "hsr-scanner-" | "hsr-scanner_" | "hsr_scanner-" | "hsr_scanner_" => "HSR-Scanner",
        _ => return None,
    };
    let b = time.as_bytes();
    if !matches!(b[10], b't' | b'_' | b' ' | b'-')
        || !matches!(b[13], b'-' | b'_')
        || !matches!(b[16], b'-' | b'_')
        || b[4] != b'-'
        || b[7] != b'-'
        || &time[..4] == "0000"
        || &time[17..] >= "60"
    {
        return None;
    }
    let date = format!(
        "{} {}:{}:{}",
        &time[..10],
        &time[11..13],
        &time[14..16],
        &time[17..]
    );
    let dt = NaiveDateTime::parse_from_str(&date, "%Y-%m-%d %H:%M:%S").ok()?;
    (dt.to_string() == date).then_some((date, source))
}
#[cfg(windows)]
fn identity(f: &fs::File) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT,
    };
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: the borrowed file owns this live handle. Read the output only after success.
    let info = unsafe {
        if GetFileInformationByHandle(f.as_raw_handle(), info.as_mut_ptr()) == 0 {
            return None;
        }
        info.assume_init()
    };
    (info.nNumberOfLinks == 1 && info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        .then_some((u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow))
}
#[cfg(unix)]
fn identity(f: &fs::File) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata().ok()?;
    (m.nlink() == 1).then_some(m.ino())
}
fn safe(path: &Path) -> Option<(fs::File, String, u64)> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(1);
    }
    let file = opts.open(path).ok()?;
    let stat = file.metadata().ok()?;
    let n = stat.len();
    if !stat.is_file() || !(1..=LIMIT).contains(&n) {
        return None;
    }
    let inode = identity(&file)?;
    let stamp = stat
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let key = digest(format!("{}:{stamp}:{n}:{inode}", path.display()).as_bytes());
    Some((file, key, n))
}
fn plain_dir(path: &Path) -> bool {
    path.ancestors().all(|p| {
        p.symlink_metadata().is_ok_and(|m| {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x400 != 0 {
                    return false;
                }
            }
            m.is_dir() && !m.is_symlink()
        })
    })
}
pub struct Exports(Vec<PathBuf>);
impl Exports {
    pub fn configured(root: &Path) -> Self {
        let mut dirs = vec![root.join("imports")];
        let extra = std::env::var_os("HSR_EXPORT_DIR").map(PathBuf::from);
        if let Some(p) = extra.filter(|p| p.is_absolute()) {
            dirs.push(p);
        }
        Self(dirs)
    }
    pub fn isolated(root: &Path) -> Self {
        Self(vec![root.join("imports")])
    }
    fn entries(&self) -> Vec<(PathBuf, Value)> {
        let mut found = Vec::new();
        for dir in &self.0 {
            let Ok(dir) = std::path::absolute(dir) else {
                continue;
            };
            if !plain_dir(&dir) {
                continue;
            }
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for e in entries.flatten() {
                let Some((date, source)) = e.file_name().to_str().and_then(filename) else {
                    continue;
                };
                let path = e.path();
                if let Some((_, key, bytes)) = safe(&path) {
                    found.push((
                        path,
                        json!({"key":key,"bytes":bytes,"date":date,"source":source}),
                    ));
                }
            }
        }
        found.sort_by(|a, b| {
            b.1["date"]
                .as_str()
                .cmp(&a.1["date"].as_str())
                .then(a.0.cmp(&b.0))
        });
        found.dedup_by(|a, b| a.1["key"] == b.1["key"]);
        found.truncate(30);
        found
    }
    pub fn list(&self) -> Value {
        json!({"files":self.entries().into_iter().map(|(_,v)|v).collect::<Vec<_>>()})
    }
    pub fn preview(&self, db: &Catalog, version: &str, key: &str) -> Result<Value> {
        if !release::hash(key, 64) {
            return Err(Invalid(GONE));
        }
        let (path, v) = self
            .entries()
            .into_iter()
            .find(|(_, x)| x["key"] == key)
            .ok_or(Invalid(GONE))?;
        let (f, current, n) = safe(&path).ok_or(Invalid(BAD))?;
        if current != key {
            return Err(Invalid(BAD));
        }
        let mut raw = vec![];
        f.take(LIMIT + 1)
            .read_to_end(&mut raw)
            .map_err(|_| Invalid(BAD))?;
        if raw.len() as u64 != n || !self.entries().iter().any(|(_, x)| x["key"] == key) {
            return Err(Invalid(BAD));
        }
        let doc = serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))
            .map_err(|_| Invalid(BAD))?;
        star_application::data::preview(
            db,
            version,
            text(&v["date"])?,
            v["source"] == "光锥清单",
            doc,
        )
        .map_err(Error::Business)
    }
}
