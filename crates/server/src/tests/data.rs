use super::*;
use sha2::{Digest, Sha256};
use std::{fs, net::SocketAddr};
fn body(v: &Value) -> String {
    let s = v.to_string();
    format!("Content-Length: {}\r\n\r\n{s}", s.len())
}
async fn get(addr: SocketAddr, path: &str, code: u16, mime: &str) -> Vec<u8> {
    let mut c = TcpStream::connect(addr).await.unwrap();
    c.write_all(
        format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\n\r\n").as_bytes(),
    )
    .await
    .unwrap();
    let mut buf = vec![];
    c.read_to_end(&mut buf).await.unwrap();
    let n = buf.windows(4).position(|x| x == b"\r\n\r\n").unwrap();
    let h = std::str::from_utf8(&buf[..n]).unwrap();
    assert!(h.starts_with(&format!("HTTP/1.1 {code} ")), "{path}: {h}");
    assert!(h.contains(&format!("content-type: {mime}")));
    buf.split_off(n + 4)
}
#[tokio::test]
async fn resource_allowlist_and_boundaries() {
    let tmp = tempfile::tempdir().unwrap();
    let dist = tmp.path();
    fs::create_dir(dist.join("assets")).unwrap();
    fs::write(dist.join("index.html"), b"offline").unwrap();
    fs::write(dist.join("assets/main.js"), b"ok").unwrap();
    let mut service = Service::new(None);
    service.dist = dist.into();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(listen(listener, Arc::new(service)));
    assert_eq!(get(addr, "/", 200, "text/html").await, b"offline");
    get(addr, "/assets/main.js?v=1", 200, "text/javascript").await;
    for path in [
        "/assets/../index.html",
        "/assets/%2e%2e/main.js",
        "/assets/secret.txt",
        "/rank",
        "/api/unknown",
        "/data/unknown",
        "/lab/unknown",
        "/avatars/bad.png",
        "/portraits/0.webp",
    ] {
        get(addr, path, 404, "application/json").await;
    }
    for path in [
        "/wiki-icons.json",
        "/duo",
        "/multihit",
        "/equipment-demo",
        "/lab-stars.json",
        "/lab-zero.json",
    ] {
        let raw = get(addr, path, 200, "application/json").await;
        serde_json::from_slice::<Value>(&raw).unwrap();
    }
    assert!(get(addr, "/definitions.js", 200, "text/javascript")
        .await
        .starts_with(b"const definitions = "));
    for path in [
        "status",
        "avatars",
        "dossier",
        "cones",
        "stock-list",
        "stock-preview",
        "endgame",
        "enemy-icons",
        "check",
        "stage",
        "apply",
        "rollback",
    ] {
        let path = format!("/data/{path}");
        assert_eq!(send(addr, &path, "@local", "", JSON).await.0, 403);
        assert_eq!(
            send(addr, &path, "@local", SAME, "Content-Length: 4097\r\n\r\n")
                .await
                .0,
            413
        );
        assert_eq!(
            send(
                addr,
                &path,
                "@local",
                SAME,
                &body(&json!({"url":"forbidden"}))
            )
            .await
            .0,
            422
        );
    }
    let chunks = format!(
        "Transfer-Encoding: chunked\r\n\r\n1000\r\n{}\r\n1\r\n \r\n0\r\n\r\n",
        " ".repeat(4096)
    );
    assert_eq!(
        send(addr, "/data/status", "@local", SAME, &chunks).await.0,
        413
    );
    server.abort();
}
fn copy_data(root: &Path) {
    let src = PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let p = star_infrastructure::sync::pointer(&src).unwrap();
    for dir in [
        PathBuf::new(),
        PathBuf::from("releases").join(p["active"].as_str().unwrap()),
    ] {
        let from = src.join(&dir);
        let to = root.join(dir);
        fs::create_dir_all(&to).unwrap();
        let m: Value =
            serde_json::from_slice(&fs::read(from.join("snapshot.json")).unwrap()).unwrap();
        for file in m["outputs"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .chain(["snapshot.json"])
        {
            fs::copy(from.join(file), to.join(file)).unwrap();
        }
    }
    fs::create_dir(root.join("endgame")).unwrap();
    for file in ["current.json", "expansion.json", "endgame/endgame.json"] {
        fs::copy(src.join(file), root.join(file)).unwrap();
    }
}
#[tokio::test]
#[ignore = "requires frozen STAR_TEST_DATA and isolated HSR_EXPORT_DIR"]
async fn switch_reload_and_fail_closed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy_data(root);
    let app = Arc::new(load(root).unwrap());
    let active = app.db.fingerprint().to_owned();
    let service = Arc::new(Service::new(Some(app)));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(listen(listener, service.clone()));
    let post = |path: &'static str, v: Value| async move {
        send(addr, path, "@local", SAME, &body(&v)).await
    };
    let guard = service.jobs.clone().acquire_owned().await.unwrap();
    assert_eq!(post("/data/status", json!({})).await.0, 409);
    let (_, before) = post("/lab/options", json!({})).await;
    drop(guard);
    assert_eq!(post("/data/status", json!({})).await.1["active"], active);
    let library = || async {
        serde_json::from_slice::<Value>(
            &get(addr, "/dossier/index.json", 200, "application/json").await,
        )
        .unwrap()
    };
    let guide = library().await;
    assert_eq!(guide["release"], active);
    assert_eq!(guide["characters"].as_array().unwrap().len(), 101);
    assert_eq!(guide["cones"].as_array().unwrap().len(), 174);
    assert_eq!(guide["mainAffixes"].as_object().unwrap().len(), 29);
    assert_eq!(guide["subAffixes"].as_object().unwrap().len(), 4);
    let pieces: Vec<_> = guide["sets"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["pieces"].as_array().unwrap())
        .collect();
    assert_eq!(pieces.len(), 806);
    for p in pieces {
        assert!(guide["mainAffixes"][p["mainGroup"].as_str().unwrap()].is_array());
        assert!(guide["subAffixes"][p["subGroup"].as_str().unwrap()].is_array());
    }
    get(addr, "/dossier/../index.html", 404, "application/json").await;
    get(addr, "/dossier/fake.webp", 404, "application/json").await;
    let png = b"\x89PNG\r\n\x1a\nsynthetic";
    let hash = format!("{:x}", Sha256::digest(png));
    let url = format!("/dossier/relic/{hash}.png");
    let cache = root.join("relic-cache");
    fs::create_dir(&cache).unwrap();
    let icon = cache.join(format!("{hash}.png"));
    fs::write(&icon, png).unwrap();
    let mut wiki = json!({"source":"MiHoYoSRWiki","release":active,"items":{"101:HEAD":{"page":1,"url":"https://act-upload.mihoyo.com/sr-wiki/a/b/c/d/test.png","set":"云无留迹的过客","slot":"HEAD","name":"过客的逢春木簪","sha256":hash}}});
    let index = cache.join("index.json");
    fs::write(&index, wiki.to_string()).unwrap();
    assert_eq!(get(addr, &url, 200, "image/png").await, png);
    let art = library().await;
    assert_eq!(art["sets"][0]["pieces"][0]["art"], hash);
    fs::write(&icon, b"bad").unwrap();
    get(addr, &url, 404, "application/json").await;
    fs::write(&icon, png).unwrap();
    wiki["release"] = "0".repeat(64).into();
    fs::write(&index, wiki.to_string()).unwrap();
    get(addr, &url, 404, "application/json").await;
    let invalid = json!({"active":active,"target":"builtin","confirm":1});
    assert_eq!(post("/data/rollback", invalid).await.0, 422);
    let change = json!({"active":active,"target":"builtin","confirm":true});
    assert_eq!(
        post("/data/rollback", change.clone()).await.1["active"],
        "builtin"
    );
    assert_eq!(post("/data/rollback", change).await.0, 422);
    assert_eq!(post("/catalog", json!({})).await.1["version"], "builtin");
    let (_, after) = post("/lab/options", json!({})).await;
    assert_ne!(before["pin"], after["pin"]);
    assert!(after["pin"].is_string());
    assert_eq!(
        library().await["release"],
        after["pin"].as_str().unwrap().split(':').nth(1).unwrap()
    );
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../contracts/v1/examples/demo.json")).unwrap();
    assert_eq!(
        post("/lab/run", fixture["cases"][1]["body"].clone())
            .await
            .0,
        422
    );
    let current = star_infrastructure::sync::pointer(root).unwrap();
    star_infrastructure::sync::switch(root, &current, &active).unwrap();
    assert_eq!(
        post("/lab/options", json!({})).await.1["pin"],
        before["pin"]
    );
    for (dir, url, ext, mime) in [
        ("avatar-cache", "avatars", "png", "image/png"),
        ("dossier-cache", "portraits", "webp", "image/webp"),
    ] {
        let raw = b"fixture";
        let hash = format!("{:x}", Sha256::digest(raw));
        let path = format!("/{url}/{hash}.{ext}");
        let file = root.join(dir).join(format!("{hash}.{ext}"));
        fs::create_dir(root.join(dir)).unwrap();
        fs::write(&file, raw).unwrap();
        assert_eq!(get(addr, &path, 200, mime).await, raw);
        if url == "portraits" {
            get(
                addr,
                &format!("/dossier/{hash}.webp"),
                404,
                "application/json",
            )
            .await;
        }
        fs::write(file, b"corrupt").unwrap();
        get(addr, &path, 404, "application/json").await;
    }
    for path in ["/avatar-cache.json", "/enemy-icons.json"] {
        assert_eq!(get(addr, path, 200, "application/json").await, b"{}");
    }
    assert!(
        get(addr, "/endgame.json", 200, "application/json")
            .await
            .len()
            > 1000
    );
    fs::write(root.join("endgame/endgame.json"), b"broken").unwrap();
    assert_eq!(post("/lab/options", json!({})).await.0, 503);
    assert_eq!(post("/panel", json!({"id":"1002"})).await.0, 200);
    assert_eq!(
        get(addr, "/endgame.json", 200, "application/json").await,
        b"{}"
    );
    server.abort();
}
