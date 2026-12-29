mod assets;
mod service;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::{Body, Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{HeaderMap, Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{json, Value};
use service::Service;
use star_application::{
    content::Roster,
    lab::{Error, Lab, Operation},
};
use star_infrastructure::sync::Center;
use star_infrastructure::{catalog::Catalog, read_archive};
use std::path::{Path, PathBuf};
use std::{convert::Infallible, io, net::Ipv4Addr, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::Semaphore, time::timeout};

const LIMIT: usize = 8 * 1024 * 1024;
struct Backend {
    db: Arc<Catalog>,
    root: PathBuf,
    lab: Option<Lab>,
    viewers: Arc<Semaphore>,
}
enum Route {
    Lab(Operation),
    Run,
    Panel,
    Catalog,
    Inventory,
    Score,
    Optimize,
    CombatData,
    Guides,
    Apply,
    Data(String),
}
impl Backend {
    fn apply(&self, q: &Value, stop: &dyn Fn() -> bool) -> Result<Value, Error> {
        let book = star_infrastructure::guides::load(&self.db).map_err(|_| Error::Unsupported)?;
        star_application::guides::apply(self.db.as_ref(), self.lab.as_ref(), &book, q, stop)
            .map_err(Error::Message)
    }
    fn viewer(&self, route: Route, q: &Value) -> Result<Value, Error> {
        match route {
            Route::CombatData => {
                if !q
                    .as_object()
                    .is_some_and(|o| o.keys().all(|k| matches!(k.as_str(), "id" | "eidolon")))
                {
                    return Err(Error::Invalid("未知战斗数据参数"));
                }
                let id = q
                    .get("id")
                    .map(|x| {
                        x.as_str()
                            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                            .ok_or(Error::Invalid("角色 ID 无效"))
                    })
                    .transpose()?;
                let rank = q
                    .get("eidolon")
                    .map_or(Some(0), Value::as_u64)
                    .filter(|n| *n <= 6)
                    .ok_or(Error::Invalid("星魂应为 0–6 的整数"))?;
                if let Some(id) = id {
                    let key = id
                        .to_owned()
                        .try_into()
                        .map_err(|_| Error::Invalid("角色 ID 无效"))?;
                    self.db
                        .character(&key)
                        .map_err(|_| Error::Invalid("角色 ID 无效"))?;
                }
                let mut data = self
                    .db
                    .combat_data(
                        &self.root,
                        id,
                        star_domain::Eidolon::try_from(rank as u8).map_err(Error::Invalid)?,
                    )
                    .map_err(|_| Error::Unsupported)?;
                star_application::guides::annotate(self.lab.as_ref(), &mut data, rank as u8);
                Ok(data)
            }
            Route::Apply => self.apply(q, &|| false),
            Route::Guides => {
                if q != &json!({}) {
                    return Err(Error::Invalid("攻略目录仅接受空对象"));
                }
                star_infrastructure::guides::load(&self.db).map_err(|_| Error::Unsupported)
            }
            Route::Catalog => star_application::classic::directory(
                self.db
                    .directory(&self.root)
                    .map_err(|_| Error::Unsupported)?,
            )
            .map_err(Error::Message),
            Route::Inventory => star_application::equipment::inventory::import(self.db.as_ref(), q)
                .map_err(Error::Message),
            Route::Score => star_application::equipment::scoring::scores(self.db.as_ref(), q)
                .map_err(Error::Message),
            Route::Panel => star_application::equipment::build::viewer_panel(self.db.as_ref(), q)
                .map_err(|e| Error::Message(format!("Invalid build: {e:?}"))),
            Route::Run => {
                let historical;
                let db = if q.get("scenario").is_some() && q["snapshot"] != self.db.fingerprint() {
                    historical =
                        Catalog::for_replay(&self.root, q["snapshot"].as_str().unwrap_or_default())
                            .map_err(|_| {
                                Error::Invalid("Replay schema or data snapshot mismatch")
                            })?;
                    &historical
                } else {
                    self.db.as_ref()
                };
                star_application::classic::execute(db, q, true).map_err(Error::Message)
            }
            Route::Data(_) | Route::Lab(_) | Route::Optimize => Err(Error::Unsupported),
        }
    }
}

fn error(status: StatusCode) -> Response<Full<Bytes>> {
    let message = status.canonical_reason().unwrap_or("Request failed");
    response(status, json!({"error": message}))
}

fn response(status: StatusCode, body: Value) -> Response<Full<Bytes>> {
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap()
}

fn single(headers: &HeaderMap, name: &str, expected: &str) -> bool {
    let mut values = headers.get_all(name).iter();
    values.next().is_some_and(|v| v == expected) && values.next().is_none()
}

async fn dispatch(
    req: Request<Incoming>,
    host: &str,
    server: &Arc<Service>,
) -> Response<Full<Bytes>> {
    let headers = req.headers();
    let path = req.uri().path();
    let protected = path.starts_with("/lab/")
        || path.starts_with("/data/")
        || path.starts_with("/guides/")
        || path == "/combat/data";
    if !single(headers, "host", host)
        || req.uri().authority().is_some_and(|a| a.as_str() != host)
        || req.uri().scheme_str().is_some_and(|s| s != "http")
        || ((protected || headers.contains_key("origin"))
            && !single(headers, "origin", &format!("http://{host}")))
    {
        return error(StatusCode::FORBIDDEN);
    }
    let route = match path {
        "/lab/options" => Route::Lab(Operation::Options),
        "/lab/run" => Route::Lab(Operation::Run),
        "/lab/axis" => Route::Lab(Operation::Axis),
        "/lab/plan" => Route::Lab(Operation::Plan),
        "/lab/allocate" => Route::Lab(Operation::Allocate),
        "/run" => Route::Run,
        "/panel" => Route::Panel,
        "/catalog" => Route::Catalog,
        "/inventory" => Route::Inventory,
        "/score" => Route::Score,
        "/optimize" => Route::Optimize,
        "/combat/data" => Route::CombatData,
        "/guides/list" => Route::Guides,
        "/guides/apply" => Route::Apply,
        p if Center::supports(p) => Route::Data(p.to_owned()),
        p if req.method() == Method::GET => return server.resource(p).await,
        _ => return error(StatusCode::NOT_FOUND),
    };
    if req.method() != Method::POST {
        return error(StatusCode::METHOD_NOT_ALLOWED);
    }
    if !single(headers, "content-type", "application/json") {
        return error(StatusCode::BAD_REQUEST);
    }
    let limit = if matches!(route, Route::Data(_)) {
        4096
    } else {
        LIMIT
    };
    if req.body().size_hint().lower() > limit as u64 {
        return error(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let Ok(body) = timeout(
        Duration::from_secs(10),
        Limited::new(req.into_body(), limit).collect(),
    )
    .await
    else {
        return error(StatusCode::REQUEST_TIMEOUT);
    };
    let bytes = match body {
        Ok(body) => body.to_bytes(),
        Err(e) if e.is::<LengthLimitError>() => return error(StatusCode::PAYLOAD_TOO_LARGE),
        Err(_) => return error(StatusCode::BAD_REQUEST),
    };
    if bytes.is_empty() {
        return error(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let Ok(q @ Value::Object(_)) = serde_json::from_slice(&bytes) else {
        return error(StatusCode::BAD_REQUEST);
    };
    if let Route::Data(path) = route {
        return server.data(path, q).await;
    }
    let Some(lab) = server.snapshot().await else {
        return error(StatusCode::SERVICE_UNAVAILABLE);
    };
    let heavy = match route {
        Route::Optimize | Route::Lab(Operation::Plan | Operation::Allocate) => true,
        Route::Apply if matches!(q["action"].as_str(), Some("optimize" | "allocate")) => true,
        Route::Lab(Operation::Axis) => {
            q["edit"]["mode"] == "optimize" || q["edit"]["continue"] == true
        }
        Route::Lab(_) => false,
        _ => {
            let Ok(permit) = lab.viewers.clone().try_acquire_owned() else {
                return error(StatusCode::CONFLICT);
            };
            let backend = lab.clone();
            let result = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                backend.viewer(route, &q)
            })
            .await
            .unwrap_or(Err(Error::Unsupported));
            return respond(result);
        }
    };
    if matches!(route, Route::Lab(_)) && lab.lab.is_none() {
        return error(StatusCode::SERVICE_UNAVAILABLE);
    }
    let result = if heavy {
        let Ok(permit) = server.search.clone().try_acquire_owned() else {
            return error(StatusCode::CONFLICT);
        };
        let lab = lab.clone();
        let (stop, mut check) = tokio::sync::oneshot::channel::<()>();
        let task = tokio::task::spawn_blocking(move || {
            let _guard = permit;
            let start = std::time::Instant::now();
            let check = std::cell::RefCell::new(&mut check);
            let cancelled = || {
                start.elapsed() > Duration::from_secs(90)
                    || !matches!(
                        check.borrow_mut().try_recv(),
                        Err(tokio::sync::oneshot::error::TryRecvError::Empty)
                    )
            };
            match route {
                Route::Apply => lab.apply(&q, &cancelled),
                Route::Optimize => {
                    star_application::equipment::optimize::optimize(lab.db.as_ref(), &q, &cancelled)
                        .map_err(Error::Message)
                }
                Route::Lab(op) => lab
                    .lab
                    .as_ref()
                    .unwrap()
                    .execute_controlled(op, &q, &cancelled),
                _ => Err(Error::Unsupported),
            }
        });
        let result = task.await.unwrap_or(Err(Error::Unsupported));
        drop(stop);
        result
    } else {
        let Route::Lab(op) = route else {
            return error(StatusCode::NOT_FOUND);
        };
        lab.lab.as_ref().unwrap().execute(op, &q)
    };
    respond(result)
}
fn respond(result: Result<Value, Error>) -> Response<Full<Bytes>> {
    match result {
        Ok(out) => response(StatusCode::OK, out),
        Err(Error::Invalid(msg)) => {
            response(StatusCode::UNPROCESSABLE_ENTITY, json!({"error":msg}))
        }
        Err(Error::Message(msg)) => {
            response(StatusCode::UNPROCESSABLE_ENTITY, json!({"error":msg}))
        }
        Err(Error::Illegal(step)) => response(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"error":format!("第 {step} 步不合法：检查行动人、能量、战技点和目标")}),
        ),
        Err(Error::Unsupported) => response(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error":"当前 Rust 版本尚未支持此推演配置或操作"}),
        ),
    }
}

async fn serve(listener: TcpListener, lab: Option<Arc<Backend>>) -> io::Result<()> {
    let server = Arc::new(Service::new(lab));
    listen(listener, server).await
}
async fn listen(listener: TcpListener, server: Arc<Service>) -> io::Result<()> {
    let host = listener.local_addr()?.to_string();
    let slots = Arc::new(Semaphore::new(16));
    if !listener.local_addr()?.ip().is_loopback() {
        return Err(io::Error::other("仅允许回环地址"));
    }
    loop {
        let permit = Arc::clone(&slots).acquire_owned().await.unwrap();
        let (socket, _) = listener.accept().await?;
        let authority = host.clone();
        let server = server.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let service = service_fn(|req| async {
                Ok::<_, Infallible>(dispatch(req, &authority, &server).await)
            });
            let mut http = http1::Builder::new();
            http.timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(Duration::from_secs(10))
                .keep_alive(false)
                .max_buf_size(16 * 1024);
            let connection = http.serve_connection(TokioIo::new(socket), service);
            let _ = timeout(Duration::from_secs(930), connection).await;
        });
    }
}

fn load(root: &Path) -> Result<Backend, &'static str> {
    let db = Arc::new(Catalog::active(root).map_err(|_| "数值快照缺失或校验失败")?);
    let lab = read_archive(root).ok().and_then(|(archive, hash)| {
        let mut roster =
            Roster::compile(db.equipment(), |id, rank| db.inputs(id, rank).ok()).ok()?;
        if roster
            .expand(db.equipment(), |id, rank| db.inputs(id, rank).ok())
            .is_err()
        {
            eprintln!("扩展角色数据缺失，模型 3 不可用");
        }
        if roster
            .model4(db.equipment(), |id, rank| db.inputs(id, rank).ok())
            .is_err()
        {
            eprintln!("全角色规则输入缺失，模型 4 不可用");
        }
        Some(Lab::new(roster, archive, db.clone(), &hash))
    });
    if lab.is_none() {
        eprintln!("终局档案或合成配装不可用，终局接口返回 503");
    }
    Ok(Backend {
        db,
        root: root.to_owned(),
        lab,
        viewers: Arc::new(Semaphore::new(2)),
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let root = star_infrastructure::data_root();
    let lab = match load(&root) {
        Ok(lab) => Some(Arc::new(lab)),
        Err(msg) => {
            eprintln!("{msg}，请检查 STAR_DATA_DIR；推演接口返回 503");
            None
        }
    };
    let port = std::env::var("STAR_PORT")
        .unwrap_or_else(|_| {
            if star_infrastructure::package_root()
                .is_some_and(|p| p.join("dist/index.html").is_file())
            {
                "8765".into()
            } else {
                "18765".into()
            }
        })
        .parse::<u16>()
        .map_err(|_| io::Error::other("无效端口"))?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    eprintln!(
        "star-server http://{} ({})",
        listener.local_addr()?,
        if lab.is_some() {
            "replay"
        } else {
            "unavailable"
        }
    );
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--open")) {
        let url = format!("http://{}/", listener.local_addr()?);
        // Only the socket's numeric loopback address reaches the shell.
        if !std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "start", "", &url])
            .status()
            .is_ok_and(|status| status.success())
        {
            eprintln!("请在浏览器打开 {url}");
        }
    }
    serve(listener, lab).await
}

#[cfg(test)]
mod tests;
