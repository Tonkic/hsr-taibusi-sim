//! Run against the just-built release binaries, never a user's installed process.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use star_infrastructure::dist;
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};
fn binary(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}
fn clean(dir: &Path, name: &str, work: &Path) -> Command {
    let mut c = Command::new(binary(dir, name));
    c.env_clear()
        .current_dir(work)
        .env("PATH", "")
        .env("STAR_OFFLINE", "1")
        .env("STAR_PORT", "0")
        .env("HSR_EXPORT_DIR", work.join("empty"))
        .env("TEMP", work)
        .env("TMP", work);
    if let Some(system) = env::var_os("SystemRoot") {
        c.env("SystemRoot", system);
    }
    c
}
fn cli(root: &Path, work: &Path, args: &[&str]) -> Value {
    let r = clean(root, "star-cli", work).args(args).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    serde_json::from_slice(&r.stdout).unwrap()
}
struct Server(Child, SocketAddr);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Server {
    fn start(root: &Path, work: &Path) -> Self {
        let mut child = clean(root, "star-server", work)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut log = BufReader::new(child.stderr.take().unwrap());
        log.read_line(&mut line).unwrap();
        let addr = line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.strip_prefix("http://"))
            .and_then(|s| s.parse::<SocketAddr>().ok());
        if addr.is_none() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("startup failed: {line}");
        }
        let s = Self(child, addr.unwrap());
        assert!(s.1.ip().is_loopback());
        assert_ne!(s.1.port(), 8765);
        s
    }
    fn asset(&self, path: &str, expected: Option<&Value>) {
        let mut tcp = TcpStream::connect(self.1).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(
            tcp,
            "GET {path} HTTP/1.1\r\nHost: {0}\r\nOrigin: http://{0}\r\nConnection: close\r\n\r\n",
            self.1
        )
        .unwrap();
        let mut bytes = Vec::new();
        tcp.take(dist::MAX_BYTES + 8192)
            .read_to_end(&mut bytes)
            .unwrap();
        let end = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let headers = std::str::from_utf8(&bytes[..end])
            .unwrap()
            .to_ascii_lowercase();
        let Some(digest) = expected else {
            assert!(headers.starts_with("http/1.1 404 "), "{path}: {headers}");
            return;
        };
        let name = if path == "/" {
            "index.html"
        } else {
            &path[1..]
        };
        let mime = dist::mime(name).unwrap();
        assert!(headers.starts_with("http/1.1 200 "), "{path}: {headers}");
        assert!(
            headers
                .lines()
                .any(|h| h == format!("content-type: {mime}")),
            "{path}: {headers}"
        );
        assert!(headers.contains("x-content-type-options: nosniff"));
        assert!(headers.contains("connect-src 'self'"));
        assert_eq!(
            digest.as_str().unwrap(),
            format!("{:x}", Sha256::digest(&bytes[end + 4..])),
            "{path}"
        );
    }
    fn call(&self, path: &str, q: &Value, code: u16) -> Value {
        let mut tcp = TcpStream::connect(self.1).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        let raw = q.to_string();
        write!(tcp,"POST {path} HTTP/1.1\r\nHost: {0}\r\nOrigin: http://{0}\r\nContent-Type: application/json\r\nContent-Length: {1}\r\n\r\n{raw}",self.1,raw.len()).unwrap();
        let mut reply = String::new();
        tcp.read_to_string(&mut reply).unwrap();
        assert!(
            reply.starts_with(&format!("HTTP/1.1 {code} ")),
            "{path}: {}",
            reply.lines().next().unwrap_or_default()
        );
        serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap()
    }
}
#[test]
#[ignore = "requires STAR_TEST_BIN (release directory) and isolated STAR_TEST_DATA"]
fn packaged_processes_without_path() {
    let bin = PathBuf::from(env::var_os("STAR_TEST_BIN").unwrap());
    let data = PathBuf::from(env::var_os("STAR_TEST_DATA").unwrap());
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path().join("empty cwd");
    fs::create_dir(&work).unwrap();
    let dst = temp.path().join("pack");
    let root = dst.join("package");
    let backup = dst.join("recovery");
    let mut pack = clean(&bin, "star-pack", &work);
    pack.arg("assemble").arg(data).arg(&dst);
    if let Some(dist) = env::var_os("STAR_TEST_DIST") {
        pack.arg("--dist").arg(dist);
    } else {
        pack.arg("--backend-only");
    }
    let result = pack.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let verify = |dir: &Path| {
        clean(&bin, "star-pack", &work)
            .arg("verify")
            .arg(dir)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(verify(&root) && verify(&backup));
    assert!(!pack.output().unwrap().status.success());
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("star-package.json")).unwrap()).unwrap();
    let files = manifest["files"].as_object().unwrap();
    assert!(!files.keys().any(|p| p.contains("imports/")
        || p.contains("local-guides/")
        || p.contains("node_modules")
        || p.ends_with(".py")
        || p.ends_with(".dll")
        || p.contains("hsr-viewer")));
    let check = cli(&root, &work, &["check"]);
    assert_eq!(check["version"], manifest["pointer"]["active"]);
    let server = Server::start(&root, &work);
    let frontend = env::var_os("STAR_TEST_DIST").is_some();
    assert_eq!(manifest["frontend"], frontend);
    assert_eq!(files.contains_key("dist/index.html"), frontend);
    server.asset("/", files.get("dist/index.html"));
    server.asset("/lab/unknown", None);
    for (name, hash) in files {
        if let Some(path) = name.strip_prefix("dist/") {
            server.asset(&format!("/{path}"), Some(hash));
        }
    }
    let options = server.call("/lab/options", &json!({}), 200);
    assert_eq!(manifest["contract"], "1.0.0-rc.4");
    assert!(files.contains_key("MODEL4-NOTICES.txt"));
    assert_eq!(options["roster"].as_object().unwrap().len(), 15);
    server.call("/guides/list", &json!({}), 503);
    server.call("/guides/apply", &json!({"action":"team","team":38}), 503);
    let combat = server.call("/combat/data", &json!({"id":"1306","eidolon":6}), 200);
    assert_eq!(
        combat["characters"]["1306"]["coverage"]["models"],
        json!([3, 4])
    );
    let expanded = server.call("/lab/options", &json!({"model":3}), 200);
    assert_eq!(expanded["roster"].as_object().unwrap().len(), 20);
    let full = server.call("/lab/options", &json!({"model":4}), 200);
    assert_eq!(full["roster"].as_object().unwrap().len(), 101);
    let shield=server.call("/lab/run",&json!({"pin":full["pin"],"period":"1037","floor":1,"scope":"upper","teams":[[{"id":"1001"}]],"lines":[["1001:skill:1001"]]}),200);
    assert!(
        shield["states"][0]["party"][0]["mechanics"]["shield"]
            .as_f64()
            .unwrap()
            > 0.
    );
    assert_eq!(
        expanded["pin"].as_str().unwrap().split(':').nth(1).unwrap(),
        combat["release"]
    );
    let pin = options["pin"].clone();
    let examples: Value =
        serde_json::from_str(include_str!("../../../contracts/v1/examples/extended.json")).unwrap();
    for c in examples["cases"].as_array().unwrap() {
        let path = c["path"].as_str().unwrap();
        let out = server.call(path, &c["body"], c["status"].as_u64().unwrap() as u16);
        match path {
            "/lab/plan" => {
                assert_eq!(out["search"]["verified"], true);
                let mut q = c["body"].clone();
                q["teams"] = out["teams"].clone();
                q["lines"] = out["lines"].clone();
                q["auto"] = false.into();
                let r = server.call("/lab/run", &q, 200);
                assert_eq!(r["states"], out["states"]);
                assert_eq!(r["result"], out["result"]);
            }
            "/optimize" => exact(&out["results"], &c["response"]["results"], path),
            "/lab/axis" => assert_eq!(out["lines"], c["response"]["lines"]),
            _ => exact(&out, &c["response"], path),
        }
    }
    server.call(
        "/data/check",
        &json!({"active":check["version"],"channel":"live"}),
        503,
    );
    server.call("/data/endgame", &json!({}), 503);
    fs::write(
        work.join("duo.json"),
        include_bytes!("../../../examples/duo.json"),
    )
    .unwrap();
    let result = cli(
        &root,
        &work,
        &[
            "run",
            "duo.json",
            "--seed",
            "7",
            "--save",
            "saved.json",
            "--json",
        ],
    );
    assert_eq!(result["damage"], 52632.3648432);
    if let Some(file) = env::var_os("STAR_TEST_CLASSIC") {
        let old: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        assert_eq!(old["old"].as_array().unwrap().len(), 2);
        for replay in old["old"].as_array().unwrap() {
            fs::write(work.join("legacy.json"), replay.to_string()).unwrap();
            assert_eq!(
                cli(&root, &work, &["verify", "legacy.json"])["verified"],
                true
            );
            server.call("/run", replay, 200);
        }
    }
    assert_eq!(
        cli(&root, &work, &["data", "rollback"])["active"],
        "builtin"
    );
    assert_ne!(server.call("/lab/options", &json!({}), 200)["pin"], pin);
    assert_eq!(
        cli(&root, &work, &["verify", "saved.json"])["verified"],
        true
    );
    drop(server);
    fs::copy(
        backup.join("data/current.json"),
        root.join("data/current.json"),
    )
    .unwrap();
    assert!(verify(&root));
    fs::write(root.join("data/characters.json"), b"broken").unwrap();
    assert!(!verify(&root));
    assert!(verify(&backup));
    let recovered = Server::start(&backup, &work);
    assert_eq!(recovered.call("/lab/options", &json!({}), 200)["pin"], pin);
    assert_eq!(
        cli(&backup, &work, &["verify", "saved.json"])["verified"],
        true
    );
}

// JSON.stringify turns 5.0 into 5. Never round or coerce nonnumeric types.
fn exact(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Array(xs), Value::Array(ys)) => {
            assert_eq!(xs.len(), ys.len(), "{path}");
            for (k, (x, y)) in xs.iter().zip(ys).enumerate() {
                exact(x, y, &format!("{path}/{k}"));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            assert!(x.keys().eq(y.keys()), "{path}");
            for (k, v) in x {
                exact(v, &y[k], &format!("{path}/{k}"));
            }
        }
        (Value::Number(x), Value::Number(y))
            if x.is_f64() != y.is_f64() && x.as_f64().unwrap().abs() <= 9_007_199_254_740_991. =>
        {
            assert_eq!(x.as_f64(), y.as_f64(), "{path}")
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
