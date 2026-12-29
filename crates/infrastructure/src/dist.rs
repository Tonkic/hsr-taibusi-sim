//! One allowlist for the local packager and the loopback static file server.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Relative, slash-separated paths only. No URL decoding or filesystem aliases.
pub fn mime(name: &str) -> Option<&'static str> {
    match name {
        "index.html" => return Some("text/html; charset=utf-8"),
        "favicon.ico" | "favicon.svg" => {}
        _ if name.starts_with("assets/") => {}
        _ => return None,
    }
    if !name.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return None;
    }
    Some(match name.rsplit_once('.')?.1 {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "gif" => "image/gif",
        "json" => "application/json",
        _ => return None,
    })
}

#[test]
fn only_servable_paths() {
    assert_eq!(mime("assets/fonts/test-1.woff2"), Some("font/woff2"));
    assert_eq!(mime("assets/main.mjs"), mime("assets/main.js"));
    for name in [
        "assets/../index.js",
        "assets/foo./bar.js",
        "assets/.env.js",
        "assets/main.js.map",
        "assets/page.html",
        "assets//script.js",
        "assets/js",
        "assets/%2e/test.js",
        "main.js",
    ] {
        assert_eq!(mime(name), None, "{name}");
    }
}
