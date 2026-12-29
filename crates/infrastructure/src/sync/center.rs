use super::*;
use sources::Checked;
use std::path::PathBuf;
pub fn playsage_root(root: &Path) -> PathBuf {
    std::env::var_os("STAR_PLAYSAGE_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| root.join("playsage"))
}
const BAD: Error = Invalid("无效的数据管理请求");
const STALE: Error = Invalid("检查结果已过期，请重新检查");
pub(super) fn now() -> String {
    chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
        .to_rfc3339_opts(chrono::SecondsFormat::Micros, false)
}
fn fields(route: &str) -> Option<&'static [&'static str]> {
    Some(match route {
        "/data/status" | "/data/stock-list" | "/data/endgame" | "/data/enemy-icons" => &[],
        "/data/avatars" | "/data/dossier" | "/data/cones" => &["active"],
        "/data/stock-preview" => &["active", "key"],
        "/data/check" => &["active", "channel"],
        "/data/stage" => &["active", "ticket"],
        "/data/apply" => &["active", "ticket", "target", "confirm"],
        "/data/rollback" => &["active", "target", "confirm"],
        _ => return None,
    })
}
struct Session {
    ticket: String,
    checked: Checked,
    pointer: Value,
    candidate: Option<String>,
}
/// One instance per server. The caller serializes jobs without queueing them.
pub struct Center {
    root: PathBuf,
    pub(super) source: PathBuf,
    exports: stock::Exports,
    session: Option<Session>,
}
impl Center {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            source: playsage_root(root),
            exports: stock::Exports::configured(root),
            session: None,
        }
    }
    pub fn supports(route: &str) -> bool {
        fields(route).is_some()
    }
    pub fn handle(&mut self, route: &str, q: &Value) -> Result<Value> {
        self.process(route, q, &Http::new())
    }
    pub fn controlled(
        &mut self,
        route: &str,
        q: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value> {
        let get = Controlled(Http::new(), cancelled);
        get.checkpoint()?;
        let result = self.process(route, q, &get);
        if cancelled() && matches!(route, "/data/check" | "/data/stage") {
            self.session = None;
            return Err(Error::Network);
        }
        result
    }
    pub(super) fn process(&mut self, route: &str, q: &Value, get: &dyn Fetch) -> Result<Value> {
        let keys = fields(route).ok_or(BAD)?;
        if q.as_object()
            .is_none_or(|o| o.len() != keys.len() || keys.iter().any(|k| !o.contains_key(*k)))
        {
            return Err(BAD);
        }
        let root = &self.root;
        match route {
            "/data/stock-list" => return Ok(self.exports.list()),
            "/data/endgame" => return endgame::sync(root, get),
            "/data/enemy-icons" => return icons::enemies(root, get),
            _ => (),
        }
        let p = pointer(root)?;
        let active = text(&p["active"])?;
        if self.session.as_ref().is_some_and(|s| s.pointer != p) {
            self.session = None;
        }
        if route == "/data/status" {
            return status(root, true);
        }
        if q["active"] != active {
            return Err(Invalid("当前版本已变，请刷新本地状态后重新检查"));
        }
        match route {
            "/data/stock-preview" => {
                return self.exports.preview(
                    &release::open(root, active)?,
                    active,
                    text(&q["key"])?,
                )
            }
            "/data/avatars" => return icons::avatars(root, &p, get),
            "/data/dossier" | "/data/cones" => {
                return dossier::sync(root, &p, get, route == "/data/cones")
            }
            "/data/check" => {
                self.session = None;
                let checked = sources::inspect(
                    get,
                    &self.source,
                    &release::open(root, active)?,
                    text(&q["channel"])?,
                )?;
                let mut report = checked.report.clone();
                report["ticket"] = Value::Null;
                report["checked_at"] = now().into();
                if checked.eligible() {
                    if pointer(root)? != p {
                        return Err(STALE);
                    }
                    let mut bytes = [0u8; 16];
                    getrandom::fill(&mut bytes).map_err(|_| Invalid("无法生成检查票据"))?;
                    let ticket = format!("{:032x}", u128::from_be_bytes(bytes));
                    report["ticket"] = json!(ticket);
                    self.session = Some(Session {
                        ticket,
                        checked,
                        pointer: p,
                        candidate: None,
                    });
                }
                return Ok(report);
            }
            _ => (),
        }
        let target = if route == "/data/rollback" {
            p["previous"].as_str()
        } else {
            let s = self
                .session
                .as_mut()
                .filter(|s| q["ticket"] == s.ticket && s.checked.report["active"] == active)
                .ok_or(STALE)?;
            if route == "/data/stage" {
                s.candidate = None;
                let report = candidate::stage(root, get, &s.checked, None)?;
                if pointer(root)? != p {
                    self.session = None;
                    return Err(STALE);
                }
                s.candidate = Some(text(&report["candidate"])?.into());
                return Ok(report);
            }
            s.candidate.as_deref()
        };
        let target = target
            .filter(|&id| q["confirm"] == true && id != active && q["target"] == id)
            .ok_or(Invalid("目标版本无效或尚未确认，请核对后重试"))?
            .to_owned();
        self.session = None;
        get.checkpoint()?;
        switch(root, &p, &target)?;
        status(root, true)
    }
}

/// Trusted CLI operations: unlike the HTTP protocol these can choose a local source/cache.
pub fn synchronize(
    root: &Path,
    action: &str,
    source: &Path,
    channel: &str,
    cache: Option<&Path>,
) -> Result<Value> {
    if !matches!(action, "check" | "stage" | "update") {
        return Err(BAD);
    }
    let p = pointer(root)?;
    let db = release::open(root, text(&p["active"])?)?;
    let get = Http::new();
    let checked = sources::inspect(&get, source, &db, channel)?;
    if checked.report["errors"] != json!({}) {
        return Err(Error::Business(format!(
            "Source check failed: {}",
            checked.report
        )));
    }
    if action == "check" || !checked.eligible() {
        return Ok(checked.report);
    }
    let mut diff = candidate::stage(root, &get, &checked, cache)?;
    if action == "update" {
        let next = switch(root, &p, text(&diff["candidate"])?)?;
        diff["activated"] = next;
    }
    diff["report"] = checked.report;
    Ok(diff)
}
