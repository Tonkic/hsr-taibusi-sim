use super::*;
use sha2::{Digest, Sha256};
use star_infrastructure::dist;
use std::{fs, io::Read};
const JSON: &str = "application/json";
const JS: &str = "text/javascript; charset=utf-8";
fn plain(p: &Path) -> Option<fs::Metadata> {
    let m = p.symlink_metadata().ok()?;
    if m.is_symlink() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    Some(m)
}
fn file(root: &Path, name: &str, max: u64) -> Option<Vec<u8>> {
    if !plain(root)?.is_dir() {
        return None;
    }
    let mut path = root.to_owned();
    for part in name.split('/') {
        if part.is_empty()
            || part.starts_with('.')
            || part.ends_with('.')
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return None;
        }
        path.push(part);
        plain(&path)?;
    }
    let m = plain(&path)?;
    if !m.is_file() || m.len() > max {
        return None;
    }
    let mut out = vec![];
    fs::File::open(path)
        .ok()?
        .take(max + 1)
        .read_to_end(&mut out)
        .ok()?;
    ((out.len() as u64) <= max).then_some(out)
}
fn get(root: &Path, dist: &Path, p: &str) -> Option<(&'static str, Bytes)> {
    let data: &'static [u8] = match p {
        "/duo" => include_bytes!("../../../examples/duo.json"),
        "/multihit" => include_bytes!("../../../examples/multihit.json"),
        "/equipment-demo" => include_bytes!("../../../examples/equipment.synthetic.json"),
        "/lab-stars.json" => include_bytes!("../../../examples/lab-1037-stars.json"),
        "/lab-zero.json" => include_bytes!("../../../examples/lab-1037-zero.json"),
        "/wiki-icons.json" => include_bytes!("../../../ui/wiki-icons.json"),
        "/definitions.js" => {
            return Some((
                JS,
                Bytes::from_static(
                    concat!(
                        "const definitions = ",
                        include_str!("../../../ui/definitions.json"),
                        ";"
                    )
                    .as_bytes(),
                ),
            ))
        }
        "/endgame.json" | "/enemy-icons.json" | "/avatar-cache.json" => {
            let path = match p {
                "/avatar-cache.json" => "avatar-cache/index.json",
                "/enemy-icons.json" => "endgame/enemy-icons.json",
                _ => "endgame/endgame.json",
            };
            let raw = file(root, path, 64 * 1024 * 1024)
                .filter(|b| serde_json::from_slice::<Value>(b).is_ok_and(|v| v.is_object()))
                .unwrap_or_else(|| b"{}".to_vec());
            return Some((JSON, raw.into()));
        }
        _ => {
            for (prefix, dir, ext, mime) in [
                ("/avatars/", "avatar-cache", ".png", "image/png"),
                ("/portraits/", "dossier-cache", ".webp", "image/webp"),
            ] {
                if let Some(name) = p.strip_prefix(prefix) {
                    let hash = name.strip_suffix(ext)?;
                    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return None;
                    }
                    let raw = file(root, &format!("{dir}/{name}"), 16 * 1024 * 1024)?;
                    if format!("{:x}", Sha256::digest(&raw)) != hash {
                        return None;
                    }
                    return Some((mime, raw.into()));
                }
            }
            let name = match p {
                "/" => "index.html",
                _ => p.strip_prefix('/')?,
            };
            return Some((dist::mime(name)?, file(dist, name, dist::MAX_BYTES)?.into()));
        }
    };
    Some((JSON, Bytes::from_static(data)))
}
pub(super) fn serve(root: &Path, dist: &Path, p: &str) -> Response<Full<Bytes>> {
    let Some((mime, bytes)) = get(root, dist, p) else {
        return error(StatusCode::NOT_FOUND);
    };
    resource(mime, bytes)
}
fn resource(mime: &'static str, bytes: Bytes) -> Response<Full<Bytes>> {
    Response::builder().header("content-type",mime).header("cache-control","no-store").header("x-content-type-options","nosniff").header("referrer-policy","no-referrer").header("content-security-policy","default-src 'self'; connect-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'").body(Full::new(bytes)).unwrap()
}

mod library;
pub(super) use library::dossier;
