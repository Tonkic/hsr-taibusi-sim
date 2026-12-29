use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn request(path: &str, host: &str, origin: &str, body: &str, expected: u16) {
    exchange(None, path, host, origin, body, expected).await;
}

async fn exchange(
    lab: Option<Arc<Backend>>,
    path: &str,
    host: &str,
    origin: &str,
    body: &str,
    expected: u16,
) -> Value {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(serve(listener, lab));
    let (status, result) = send(addr, path, host, origin, body).await;
    server.abort();
    assert_eq!(status, expected, "{path}");
    result
}
async fn send(
    addr: std::net::SocketAddr,
    path: &str,
    host: &str,
    origin: &str,
    body: &str,
) -> (u16, Value) {
    let mut client = TcpStream::connect(addr).await.unwrap();
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\n{origin}Content-Type: application/json\r\n{body}"
    )
    .replace("@local", &addr.to_string());
    client.write_all(raw.as_bytes()).await.unwrap();
    let mut reply = String::new();
    timeout(Duration::from_secs(40), client.read_to_string(&mut reply))
        .await
        .unwrap()
        .unwrap();
    let (head, data) = reply.split_once("\r\n\r\n").unwrap();
    let expected = head
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse::<u16>()
        .unwrap();
    assert!(head.contains("content-type: application/json"));
    assert!(head.contains("cache-control: no-store"));
    let result: Value = serde_json::from_str(data).unwrap();
    if expected != 200 {
        assert!(result["error"].is_string());
    }
    (expected, result)
}

const SAME: &str = "Origin: http://@local\r\n";
const JSON: &str = "Content-Length: 2\r\n\r\n{}";

#[tokio::test]
async fn rejects_cross_origin_and_unknown_routes() {
    for origin in [
        "",
        "Origin: null\r\n",
        "Origin: http://127.0.0.1:15173\r\n",
        "Origin: http://@local\r\nOrigin: http://@local\r\n",
    ] {
        for path in [
            "/lab/options",
            "/combat/data",
            "/guides/list",
            "/guides/apply",
        ] {
            request(path, "@local", origin, JSON, 403).await;
        }
    }
    request("/lab/run", "invalid", SAME, JSON, 403).await;
    for path in ["/lab/unknown", "/rank", "/"] {
        request(path, "@local", SAME, JSON, 404).await;
    }
}

#[tokio::test]
async fn bounded_body_and_invalid_json() {
    for (body, expected) in [
        ("Content-Length: 0\r\n\r\n", 413),
        ("Content-Length: 8388609\r\n\r\n", 413),
        ("Content-Length: 1\r\n\r\n{", 400),
        ("Content-Length: 2\r\n\r\n[]", 400),
        (
            "Transfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n",
            503,
        ),
    ] {
        request("/lab/run", "@local", SAME, body, expected).await;
    }
}

#[tokio::test]
async fn examples_are_not_an_engine() {
    for file in [
        include_str!("../../../contracts/v1/examples/demo.json"),
        include_str!("../../../contracts/v1/examples/additional.json"),
    ] {
        let suite: serde_json::Value = serde_json::from_str(file).unwrap();
        for case in suite["cases"].as_array().unwrap() {
            let body = case["body"].to_string();
            let data = format!("Content-Length: {}\r\n\r\n{body}", body.len());
            request(case["path"].as_str().unwrap(), "@local", SAME, &data, 503).await;
        }
    }
}

// JSON has a single number type. Never coerce booleans or use a numeric tolerance.
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            assert!(
                x.keys().eq(y.keys()),
                "{path} keys: {:?} vs {:?}",
                x.keys(),
                y.keys()
            );
            for (k, v) in x {
                compare(v, &y[k], &format!("{path}.{k}"));
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{path}");
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                compare(u, v, &format!("{path}[{i}]"));
            }
        }
        (Value::Number(x), Value::Number(y)) => assert_eq!(x.as_f64(), y.as_f64(), "{path}"),
        _ => assert_eq!(a, b, "{path}"),
    }
}
#[tokio::test]
#[ignore = "requires frozen STAR_TEST_DATA"]
async fn real_loopback_replay() {
    let root = PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let lab = Arc::new(load(&root).unwrap());
    // The UI demo is synthetic, not a numerical oracle for the engine.
    let mut suites =
        vec![include_str!("../../../contracts/v1/examples/additional.json").to_owned()];
    if let Some(path) = std::env::var_os("STAR_TEST_REFERENCE") {
        suites.push(std::fs::read_to_string(path).unwrap());
    }
    if let Some(paths) = std::env::var_os("STAR_TEST_CASES") {
        for path in std::env::split_paths(&paths) {
            suites.push(std::fs::read_to_string(path).unwrap());
        }
    }
    for file in suites {
        let suite: Value = serde_json::from_str(&file).unwrap();
        for case in suite.get("cases").unwrap_or(&suite).as_array().unwrap() {
            let body = case["body"].to_string();
            let data = format!("Content-Length: {}\r\n\r\n{body}", body.len());
            let name = case["case"].as_str().unwrap_or("independent");
            let expected = case["status"].as_u64().unwrap() as u16;
            let mut actual = exchange(
                Some(lab.clone()),
                case["path"].as_str().unwrap(),
                "@local",
                SAME,
                &data,
                expected,
            )
            .await;
            if expected == 503 {
                continue;
            }
            if name == "options" {
                for (i, p) in actual["periods"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .enumerate()
                {
                    assert!(p["live"].is_boolean());
                    p["live"] = case["response"]["periods"][i]["live"].clone();
                }
            }
            if case["path"] == "/optimize" && expected == 200 {
                let stats = &mut actual["search"];
                assert!(stats["search_ms"].as_f64().is_some_and(|n| n >= 0.));
                stats["search_ms"] = case["response"]["search"]["search_ms"].clone();
            } else if case["response"]["search"].is_object() {
                let stats = &mut actual["search"];
                assert_eq!(stats["engine"], "rust");
                assert_eq!(stats["bridgeMs"], 0);
                assert!((1..=3).contains(&stats["threads"].as_u64().unwrap()));
                for k in ["elapsed", "kernelMs", "bridgeMs", "replayMs", "threads"] {
                    if let Some(expected) = case["response"]["search"].get(k) {
                        assert!(stats[k].as_f64().is_some_and(|n| n >= 0.));
                        stats[k] = expected.clone();
                    }
                }
            }
            compare(&actual, &case["response"], name);
            println!("{name} {expected} OK");
        }
    }
}

#[tokio::test]
#[ignore = "requires frozen STAR_TEST_DATA and STAR_GUIDE_FILE"]
async fn guides_share_search_permit_but_not_read_permit() {
    let lab = load(&PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap())).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let service = Arc::new(Service::new(Some(Arc::new(lab))));
    let permit = service.search.clone().try_acquire_owned().unwrap();
    let task = tokio::spawn(listen(listener, service));
    for (action, status) in [("allocate", 409), ("optimize", 409), ("team", 200)] {
        let text = json!({"action":action,"team":38}).to_string();
        let body = format!("Content-Length: {}\r\n\r\n{text}", text.len());
        assert_eq!(
            send(addr, "/guides/apply", "@local", SAME, &body).await.0,
            status
        );
    }
    drop(permit);
    let text = json!({"action":"allocate","team":38}).to_string();
    let body = format!("Content-Length: {}\r\n\r\n{text}", text.len());
    assert_eq!(
        send(addr, "/guides/apply", "@local", SAME, &body).await.0,
        422
    );
    task.abort();
}

#[tokio::test]
#[ignore = "requires frozen STAR_TEST_DATA"]
async fn busy_planner_does_not_block_manual_or_leak_permit() {
    let lab = load(&PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap())).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(serve(listener, Some(Arc::new(lab))));
    let fixtures: Value =
        serde_json::from_str(include_str!("../../../contracts/v1/examples/demo.json")).unwrap();
    let body = |q: &Value| {
        let text = q.to_string();
        format!("Content-Length: {}\r\n\r\n{text}", text.len())
    };
    let mut q = fixtures["cases"][2]["body"].clone();
    let manual = body(&q);
    q["lines"] = json!([[], []]);
    q["budget"] = "deep".into();
    q["floor"] = 12.into();
    q["goal"] = "stars".into();
    let plan = body(&q);
    let a = send(addr, "/lab/plan", "@local", SAME, &plan);
    let b = send(addr, "/lab/plan", "@local", SAME, &plan);
    tokio::pin!(a, b);
    let remaining =
        tokio::select! {x=&mut a=>{assert_eq!(x.0,409);b},x=&mut b=>{assert_eq!(x.0,409);a}};
    let start = std::time::Instant::now();
    let result = send(addr, "/lab/run", "@local", SAME, &manual).await;
    assert_eq!(result.0, 200);
    assert_eq!(result.1["states"][0]["active"], "1002");
    println!("manual during search: {:?}", start.elapsed());
    let (status, plan) = remaining.await;
    assert_eq!(status, 200);
    assert_eq!(plan["search"]["verified"], true);
    q["budget"] = "bad".into();
    assert_eq!(
        send(addr, "/lab/plan", "@local", SAME, &body(&q)).await.0,
        422
    );
    server.abort();
}

#[tokio::test]
#[ignore = "requires frozen STAR_TEST_DATA"]
async fn classic_and_panel() {
    let root = PathBuf::from(std::env::var_os("STAR_TEST_DATA").unwrap());
    let backend = Arc::new(load(&root).unwrap());
    let call = |path: &'static str, q: Value, status: u16| {
        let app = backend.clone();
        async move {
            let text = q.to_string();
            let data = format!("Content-Length: {}\r\n\r\n{text}", text.len());
            exchange(Some(app), path, "@local", "", &data, status).await
        }
    };
    let q: Value = serde_json::from_str(include_str!("../../../examples/multihit.json")).unwrap();
    let x = call("/run", q.clone(), 200).await;
    assert_eq!(x["frames"][1]["breaks"], 1);
    assert_eq!(x["frames"][1]["end"], 7);
    assert_eq!(x, call("/run", x["replay"].clone(), 200).await);
    let mut bad = x["replay"].clone();
    bad["result"]["events"][1]["amount"] = json!(0);
    assert!(call("/run", bad, 422).await["error"]
        .as_str()
        .unwrap()
        .contains("event 1"));
    let old = Catalog::builtin(&root, false).unwrap();
    let r = star_application::classic::execute(&old, &q, false).unwrap();
    assert_eq!(
        call("/run", r, 200).await["replay"]["snapshot"],
        old.fingerprint()
    );
    let p = call(
        "/panel",
        json!({"id":1002,"training":"max","cone":{"id":20001}}),
        200,
    )
    .await;
    assert!(p["hp"].as_f64().unwrap() > p["without_gear"]["hp"].as_f64().unwrap());
    assert_eq!(p["warnings"][0], "Cone path mismatch: base stats only");
    call("/panel", json!({"id":1002,"level":30,"ascension":0}), 422).await;
    request("/run", "@local", "Origin: null\r\n", JSON, 403).await;
}

mod data;
