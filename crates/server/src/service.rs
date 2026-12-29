use super::*;
use star_infrastructure::sync::{self, Error as DataError};
use std::{
    sync::Mutex,
    time::{Instant, SystemTime},
};
use tokio::sync::oneshot;
#[derive(PartialEq, Eq)]
struct Stamp {
    pointer: Value,
    archive: Option<(SystemTime, u64)>,
}
impl Stamp {
    fn read(root: &Path) -> Option<Self> {
        let pointer = sync::pointer(root).ok()?;
        let archive = root
            .join("endgame/endgame.json")
            .metadata()
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        Some(Self { pointer, archive })
    }
    fn matches(&self, db: &Catalog) -> bool {
        self.pointer["active"]
            == if db.manifest()["schema"] == 1 {
                "builtin"
            } else {
                db.fingerprint()
            }
    }
}
struct Current {
    stamp: Option<Stamp>,
    app: Option<Arc<Backend>>,
}
pub(super) struct Service {
    root: PathBuf,
    pub dist: PathBuf,
    current: Mutex<Current>,
    center: Mutex<Center>,
    pub search: Arc<Semaphore>,
    pub jobs: Arc<Semaphore>,
    assets: Arc<Semaphore>,
}
impl Service {
    pub fn new(app: Option<Arc<Backend>>) -> Self {
        let root = app
            .as_ref()
            .map_or_else(star_infrastructure::data_root, |b| b.root.clone());
        let dist = std::env::var_os("STAR_DIST_DIR").map_or_else(
            || {
                star_infrastructure::package_root()
                    .map_or_else(|| PathBuf::from("frontend/dist"), |p| p.join("dist"))
            },
            PathBuf::from,
        );
        let stamp = Stamp::read(&root);
        Self {
            center: Mutex::new(Center::new(&root)),
            root,
            dist,
            current: Mutex::new(Current { stamp, app }),
            search: Arc::new(Semaphore::new(1)),
            jobs: Arc::new(Semaphore::new(1)),
            assets: Arc::new(Semaphore::new(4)),
        }
    }
    fn refresh(&self, force: bool) -> Option<Arc<Backend>> {
        let mut current = self.current.lock().ok()?;
        let stamp = Stamp::read(&self.root)?;
        if force
            || current.stamp.as_ref() != Some(&stamp)
            || current
                .app
                .as_ref()
                .is_some_and(|app| !stamp.matches(&app.db))
        {
            let next = load(&self.root).ok().filter(|b| stamp.matches(&b.db));
            if Stamp::read(&self.root).as_ref() != Some(&stamp) {
                return None;
            }
            current.app = next.map(Arc::new);
            current.stamp = Some(stamp);
        }
        current.app.clone()
    }
    pub async fn snapshot(self: &Arc<Self>) -> Option<Arc<Backend>> {
        let server = self.clone();
        tokio::task::spawn_blocking(move || server.refresh(false))
            .await
            .ok()
            .flatten()
    }
    pub async fn resource(self: &Arc<Self>, path: &str) -> Response<Full<Bytes>> {
        let Ok(slot) = self.assets.clone().try_acquire_owned() else {
            return error(StatusCode::CONFLICT);
        };
        let server = self.clone();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let _slot = slot;
            if path.starts_with("/dossier/") {
                let Some(app) = server.refresh(false) else {
                    return error(StatusCode::SERVICE_UNAVAILABLE);
                };
                return assets::dossier(&app.db, &server.root, &path);
            }
            assets::serve(&server.root, &server.dist, &path)
        })
        .await
        .unwrap_or_else(|_| error(StatusCode::SERVICE_UNAVAILABLE))
    }
    pub async fn data(self: &Arc<Self>, path: String, q: Value) -> Response<Full<Bytes>> {
        let Ok(slot) = self.jobs.clone().try_acquire_owned() else {
            return error(StatusCode::CONFLICT);
        };
        let server = self.clone();
        let (stop, mut rx) = oneshot::channel::<()>();
        let task = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            let start = Instant::now();
            let rx = std::cell::RefCell::new(&mut rx);
            let cancelled = || {
                start.elapsed() >= Duration::from_secs(900)
                    || !matches!(
                        rx.borrow_mut().try_recv(),
                        Err(oneshot::error::TryRecvError::Empty)
                    )
            };
            let Ok(mut center) = server.center.lock() else {
                return error(StatusCode::SERVICE_UNAVAILABLE);
            };
            let result = center.controlled(&path, &q, &cancelled);
            if matches!(
                path.as_str(),
                "/data/apply" | "/data/rollback" | "/data/endgame"
            ) && result.is_ok()
                && server.refresh(true).is_none()
            {
                return error(StatusCode::SERVICE_UNAVAILABLE);
            }
            match result {
                Ok(v) => response(StatusCode::OK, v),
                Err(DataError::Invalid(s)) => respond(Err(Error::Invalid(s))),
                Err(DataError::Business(s)) => respond(Err(Error::Message(s))),
                Err(_) => response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    json!({"error":"数据来源、缓存或本地快照不可用，请检查本地状态"}),
                ),
            }
        });
        let reply = task
            .await
            .unwrap_or_else(|_| error(StatusCode::SERVICE_UNAVAILABLE));
        drop(stop);
        reply
    }
}
