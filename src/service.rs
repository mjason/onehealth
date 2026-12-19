use super::*;
use axum::{
    body::{Body, HttpBody},
    extract::Path,
    http::HeaderMap,
};
use chrono::NaiveDateTime;
use sha2::{Digest, Sha256};
use std::{
    os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicBool, Ordering},
};
use subtle::ConstantTimeEq;
use tokio::{fs, io::AsyncWriteExt, sync::Mutex};
type Api<T> = Result<T, Code>;
fn io(_: std::io::Error) -> Code {
    Code::INTERNAL_SERVER_ERROR
}
pub(crate) fn random() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("secure random");
    format!("{:x}", Sha256::digest(b))
}
async fn put(file: PathBuf, bytes: &[u8]) -> Api<()> {
    let tmp = file.with_extension(random());
    fs::write(&tmp, bytes).await.map_err(io)?;
    fs::rename(tmp, file).await.map_err(io)
}
async fn read(path: PathBuf) -> Value {
    serde_json::from_slice(&fs::read(path).await.unwrap_or_default()).unwrap_or_default()
}
const APPLE_INTERVAL: i64 = 2 * 60 * 60;

// The receipt records a successful check, not just a connection attempt.
// Comparing the two independent cursors also works after a restart.
#[derive(serde::Serialize, Deserialize)]
struct AppleReceipt {
    checked: i64,
    daily: String,
    history: String,
    digest: String,
}
impl AppleReceipt {
    fn decision(&self, now: i64, daily: &str, history: &str) -> Option<&'static str> {
        if self.daily != daily
            || daily == "new"
            || !(0..APPLE_INTERVAL).contains(&now.saturating_sub(self.checked))
        {
            return None;
        }
        Some(if history != "done" && self.history == history {
            "OH_HISTORY"
        } else {
            "OH_SKIP"
        })
    }
}

pub struct Service {
    pub(crate) root: PathBuf,

    pub(crate) ingest: SocketAddr,
    pub(crate) bridge_ticket: Mutex<Option<pairing::Ticket>>,
    pub(crate) ticket: Mutex<Option<pairing::Ticket>>,
    pub(crate) apple_event: Mutex<Option<String>>,
    apple_force: AtomicBool,
    pub(crate) writer: Mutex<()>,
    pub(crate) coros_lock: Mutex<()>,
    last: Mutex<String>,
}
impl Service {
    pub fn new() -> Result<Self, Error> {
        let root = env::var_os("OH_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
                if cfg!(target_os = "macos") {
                    home.join("Library/Application Support/OneHealthWeb")
                } else {
                    home.join(".local/share/onehealth-web")
                }
            });
        if !root.exists() {
            std::fs::create_dir_all(&root)?;
            std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
        }
        let root = root.canonicalize()?;
        let ingest = env::var("OH_UPLOAD_BIND")
            .unwrap_or_else(|_| {
                let ip = env::var("OH_BIND")
                    .ok()
                    .and_then(|a| a.parse::<SocketAddr>().ok())
                    .map(|a| a.ip())
                    .filter(|ip| {
                        !ip.is_unspecified()
                            && env::var_os("OH_CERT_DIR").is_none()
                            && env::var_os("OH_UPLOAD_URL").is_none()
                    })
                    .unwrap_or(std::net::Ipv4Addr::LOCALHOST.into());
                SocketAddr::new(ip, 8732).to_string()
            })
            .parse::<SocketAddr>()?;
        if ingest.ip().is_multicast()
            || (ingest.ip().is_unspecified() && env::var_os("OH_UPLOAD_URL").is_none())
        {
            return Err("set OH_UPLOAD_BIND to one specific VPN address".into());
        }
        Ok(Self {
            root,
            ingest,
            ticket: Mutex::new(None),
            bridge_ticket: Mutex::new(None),
            apple_event: Mutex::new(None),
            apple_force: AtomicBool::new(false),
            writer: Mutex::new(()),
            coros_lock: Mutex::new(()),
            last: Mutex::new(String::new()),
        })
    }
    pub fn summary(&self) -> PathBuf {
        self.root.join("summary/overview.json")
    }
    async fn run(&self, input: Option<&PathBuf>) -> Api<()> {
        let root = self.root.clone();
        let path = input.cloned();
        tokio::task::spawn_blocking(move || {
            engine::run(&root, path.as_deref()).map_err(|_| {
                let _ = engine::write(
                    &root.join("progress.txt"),
                    "未完成，请检查文件格式与数据来源".as_bytes(),
                );
                Code::UNPROCESSABLE_ENTITY
            })
        })
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)??;
        tokio::spawn(monitor::refresh(self.root.clone()));
        Ok(())
    }
    async fn cursor(&self, kind: &str) -> String {
        fs::read_to_string(self.root.join(format!("{kind}.cursor")))
            .await
            .unwrap_or_else(|_| "new".into())
    }
    async fn receipt(&self) -> Option<AppleReceipt> {
        let bytes = fs::read(self.root.join("apple.sync.json")).await.ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    // Called under the same writer lock as the upload. A duplicate is a
    // completed check but must never move the lower bound of the next query.
    async fn checked(&self, daily: String, digest: String) -> Api<()> {
        let receipt = AppleReceipt {
            checked: chrono::Utc::now().timestamp(),
            daily,
            history: self.cursor("history").await,
            digest,
        };
        put(
            self.root.join("apple.sync.json"),
            &serde_json::to_vec(&receipt).map_err(|_| Code::INTERNAL_SERVER_ERROR)?,
        )
        .await?;
        self.apple_force.store(false, Ordering::Relaxed);
        Ok(())
    }

    async fn smart_check(&self, headers: &HeaderMap) -> Api<String> {
        let Ok(_guard) = self.writer.try_lock() else {
            return Ok("OH_SKIP".into());
        };
        let daily = self.cursor("daily").await;
        let last = self.receipt().await;
        let now = chrono::Utc::now().timestamp();
        let record = |message: &str| {
            Some(format!(
                "{} · {}",
                chrono::Local::now().format("%m-%d %H:%M"),
                message
            ))
        };
        if let Some(header) = headers.get("x-oh-digest") {
            let hash = header.to_str().map_err(|_| Code::BAD_REQUEST)?;
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Code::BAD_REQUEST);
            }
            if let Some(receipt) = last
                && receipt.daily == daily
                && daily != "new"
                && hash.eq_ignore_ascii_case(&receipt.digest)
                && self
                    .root
                    .join("originals")
                    .join(format!("{}.json.ok", hash.to_ascii_lowercase()))
                    .is_file()
            {
                self.checked(daily, receipt.digest).await?;
                *self.apple_event.lock().await = record("日常记录没有变化，已跳过重复上传");
                return Ok("OH_SAME".into());
            }
            return Ok("OH_SEND".into());
        }
        if !self.apple_force.load(Ordering::Relaxed)
            && let Some(receipt) = last
            && let Some(decision) = receipt.decision(now, &daily, &self.cursor("history").await)
        {
            return Ok(decision.into());
        }
        *self.apple_event.lock().await = record("已连接，等待健康数据。若未完成，下次触发将重试");
        Ok(daily)
    }

    async fn import(
        &self,
        ext: &str,
        mut body: Body,
        marker: Option<(String, String)>,
    ) -> Api<&'static str> {
        if !matches!(ext, "zip" | "xml" | "json" | "tcx") {
            return Err(Code::BAD_REQUEST);
        }
        let _guard = self.writer.try_lock().map_err(|_| Code::CONFLICT)?;
        let limit = if ext == "json" {
            32 * 1024 * 1024u64
        } else {
            4 * 1024 * 1024 * 1024u64
        };
        if body.size_hint().lower() > limit {
            return Err(Code::PAYLOAD_TOO_LARGE);
        }
        let temp = self.root.join("upload.part");
        let mut output = fs::File::create(&temp).await.map_err(io)?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        use http_body_util::BodyExt;
        while let Some(frame) = tokio::time::timeout(Duration::from_secs(60), body.frame())
            .await
            .map_err(|_| Code::REQUEST_TIMEOUT)?
        {
            if let Ok(bytes) = frame.map_err(|_| Code::BAD_REQUEST)?.into_data() {
                size += bytes.len() as u64;
                if size > limit {
                    return Err(Code::PAYLOAD_TOO_LARGE);
                }
                output.write_all(&bytes).await.map_err(io)?;
                hash.update(bytes);
            }
        }
        output.sync_all().await.map_err(io)?;
        drop(output);
        if size == 0 {
            return Err(Code::BAD_REQUEST);
        }
        let mut empty = false;
        if ext == "json" {
            let mut v: Value = serde_json::from_slice(&fs::read(&temp).await.map_err(io)?)
                .map_err(|_| Code::BAD_REQUEST)?;
            // Shortcuts' JSON action carries the original document as one text field.
            // Hash and store the inner bytes so a retry matches a raw upload.
            if marker.is_some() && v.get("onehealthPayload").is_some() {
                let raw = v["onehealthPayload"].as_str().ok_or(Code::BAD_REQUEST)?;
                let inner: Value = serde_json::from_str(raw).map_err(|_| Code::BAD_REQUEST)?;
                if inner["schema"] != 2 || !inner["batches"].is_object() {
                    return Err(Code::BAD_REQUEST);
                }
                hash = Sha256::new();
                hash.update(raw.as_bytes());
                let mut file = fs::File::create(&temp).await.map_err(io)?;
                file.write_all(raw.as_bytes()).await.map_err(io)?;
                file.sync_all().await.map_err(io)?;
                v = inner;
            }
            let batches = v["batches"].as_object().ok_or(Code::BAD_REQUEST)?;
            if marker.as_ref().is_some_and(|(k, _)| k == "history")
                && v["schema"] == 2
                && [
                    "SleepAnalysis",
                    "RestingHeartRate",
                    "HeartRateVariabilitySDNN",
                    "VO2Max",
                    "BodyMass",
                    "BodyFatPercentage",
                ]
                .iter()
                .all(|k| batches.get(*k) == Some(&json!({})))
                && batches.len() == 6
            {
                empty = true
            }
        }
        let digest = format!("{:x}", hash.finalize());
        let name = format!("{digest}.{ext}");
        let dir = self.root.join("originals");
        fs::create_dir_all(&dir).await.map_err(io)?;
        let path = dir.join(&name);
        let done = path.with_extension(format!("{ext}.ok"));
        if !empty && !done.exists() {
            fs::rename(&temp, &path).await.map_err(io)?;
            if let Err(e) = self.run(Some(&path)).await {
                if e == Code::UNPROCESSABLE_ENTITY {
                    let _ = fs::remove_file(&path).await;
                }
                return Err(e);
            }
            put(done, b"ok").await?;
        } else {
            let _ = fs::remove_file(temp).await;
        }
        if let Some((kind, mut stamp)) = marker {
            let old = self.cursor(&kind).await;
            let history = kind == "history";
            if old == "new" || old != "done" && (if history { stamp < old } else { stamp > old }) {
                if history && stamp.as_str() < "2014-01-01" {
                    stamp = "done".into()
                }
                put(self.root.join(format!("{kind}.cursor")), stamp.as_bytes()).await?;
            }
            if !history && (old == "new" || stamp >= old) {
                self.checked(stamp, digest).await?;
            }
        }
        Ok("OH_OK")
    }
    async fn coros(&self, mode: &str, id: Option<String>) -> Api<()> {
        let _lock = self.coros_lock.try_lock().map_err(|_| Code::CONFLICT)?;
        if !matches!(
            mode,
            "sync" | "history" | "archive" | "retry" | "pause" | "restore"
        ) {
            return Err(Code::BAD_REQUEST);
        }
        *self.last.lock().await = "正在处理高驰任务".into();
        let failed = coros::run(&self.root.join("coros"), mode, id).await;
        let Ok(failed) = failed else {
            *self.last.lock().await = "高驰任务失败，请检查登录状态与网络".into();
            return Err(Code::BAD_GATEWAY);
        };
        *self.last.lock().await = if failed {
            "部分高驰查询失败，请重试"
        } else {
            "高驰任务已完成"
        }
        .into();
        {
            let _writer = self.writer.lock().await;
            self.run(None).await?;
        }
        Ok(())
    }
}
pub async fn init(s: Shared) -> Result<(), Error> {
    let svc = &s.svc;
    let upload = TcpListener::bind(svc.ingest).await?;
    svc.run(None)
        .await
        .map_err(|_| "Web engine failed to initialize")?;
    let migration = s.clone();
    tokio::spawn(async move {
        let _guard = migration.svc.writer.lock().await;
        let root = migration.svc.root.clone();
        if !matches!(
            tokio::task::spawn_blocking(move || engine::backfill_pulse(&root)).await,
            Ok(Ok(()))
        ) {
            let _ = engine::write(
                &migration.svc.root.join("progress.txt"),
                "历史心率索引未完成，请检查原始文件".as_bytes(),
            );
        }
    });
    let ingest = Router::new()
        .route(
            "/apple/bridge",
            get(bridge_check)
                .post(bridge_upload)
                .layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
        .route("/apple/{kind}", get(checkpoint).post(push))
        .layer(middleware::from_fn_with_state(s.clone(), authenticate))
        .merge(pairing::routes())
        .with_state(s.clone());
    tokio::spawn(async move {
        let _ = axum::serve(upload, ingest).await;
    });
    let mcp_ip = env::var("OH_MCP_IP").ok();
    if let Some(ip) = mcp_ip {
        let token = env::var("ONEHEALTH_TOKEN")?;
        if token.len() < 32 {
            return Err("ONEHEALTH_TOKEN too short".into());
        }
        mcp::listen(svc.root.clone(), ip, token)
            .await
            .map_err(|_| "MCP bind failed")?;
    }
    tokio::spawn(async move {
        let svc = &s.svc;
        let mut next = tokio::time::Instant::now();
        let mut date = chrono::Local::now().date_naive();
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let today = chrono::Local::now().date_naive();
            if date != today {
                let _w = svc.writer.lock().await;
                if svc.run(None).await.is_ok() {
                    date = today;
                }
            }
            if !svc.root.join("auto").exists() {
                next = tokio::time::Instant::now();
                continue;
            }
            if tokio::time::Instant::now() >= next {
                let result = svc.coros("sync", None).await;
                next = tokio::time::Instant::now()
                    + Duration::from_secs(if result.is_ok() { 21600 } else { 1800 });
                if result.is_ok() {
                    let _ = svc.coros("archive", None).await;
                }
            } else {
                let p = read(svc.root.join("coros/progress.json")).await;
                let total = p["total"].as_u64().unwrap_or(0);
                let done = p["done"].as_u64().unwrap_or(0);
                let archived = p["archived"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|v| v["items"].as_array().map_or(0, Vec::len) as u64)
                            .sum::<u64>()
                    })
                    .unwrap_or(0);
                if total > done + archived + p["errors"].as_u64().unwrap_or(0) {
                    let _ = svc.coros("archive", None).await;
                }
            }
        }
    });
    Ok(())
}
async fn authenticate(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let record = |message: &str| {
        Some(format!(
            "{} · {}",
            chrono::Local::now().format("%m-%d %H:%M"),
            message
        ))
    };
    let daily = req.uri().path() == "/apple/daily";
    let posting = req.method() == "POST";
    let smart = daily && !posting && smart_client(req.headers());
    let empty_body = posting && req.body().size_hint().exact() == Some(0);
    let key = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("");
    if req.headers().contains_key("origin") || key.len() != 64 {
        if daily && !req.headers().contains_key("origin") {
            *s.svc.apple_event.lock().await =
                record("未收到完整令牌，请检查指令首个文本及反向代理的 Authorization 请求头");
        }
        return Code::UNAUTHORIZED.into_response();
    }
    if req.uri().path() == "/apple/bridge" {
        let mut lock = s.svc.bridge_ticket.lock().await;
        let digest = Sha256::digest(key.as_bytes());
        let path = s.svc.root.join("bridge.sha256");
        if req.method() == "GET" && lock.as_ref().is_some_and(|t| t.valid(key, true)) {
            if let Err(code) = put(path, &digest).await {
                return code.into_response();
            }
            *lock = None;
        } else if !bool::from(fs::read(path).await.unwrap_or_default().ct_eq(&digest)) {
            return Code::UNAUTHORIZED.into_response();
        }
        drop(lock);
        return next.run(req).await;
    }
    {
        let mut lock = s.svc.ticket.lock().await;
        let digest = Sha256::digest(key.as_bytes());
        if lock.as_ref().is_some_and(|t| t.valid(key, true))
            && req.method() == "GET"
            && req.uri().path() == "/apple/daily"
        {
            if let Err(code) = put(s.svc.root.join("upload.sha256"), &digest).await {
                return code.into_response();
            }
            *lock = None;
            s.svc.apple_force.store(true, Ordering::Relaxed);
        } else {
            let expected = fs::read(s.svc.root.join("upload.sha256"))
                .await
                .unwrap_or_default();
            if !bool::from(expected.ct_eq(&digest)) {
                *s.svc.apple_event.lock().await =
                    record("令牌无效或已过期，请重新扫码并替换指令中的配置");
                return Code::UNAUTHORIZED.into_response();
            }
        }
    }
    let mut response = next.run(req).await;
    let status = response.status();
    if (daily && !smart) || posting || !status.is_success() {
        let message = match (status.as_u16(), daily, posting) {
            (200, true, false) => {
                "已连接，等待健康数据。若一直停留在这里，请解锁 iPhone 并检查健康权限"
            }
            (200, true, true) => "日常数据已保存",
            (200, false, _) => "日常数据和本批历史记录已同步",
            (413, _, _) => "上传过大，请检查上传限制",
            (422, true, _) => "没有可导入的日常数据，请检查健康读取权限和近期样本",
            (422, false, _) => "历史数据无法导入，请检查历史样本",
            (400, _, _) if empty_body => "收到空正文（0 字节），请下载安装 JSON 上传版快捷指令",
            (400, true, _) => "日常数据格式或时间无效，未保存本批数据",
            (400, false, _) => "历史数据格式或时间无效，未推进回填进度",
            _ => "同步请求未完成，请稍后重试",
        };
        *s.svc.apple_event.lock().await = record(message);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
}
fn smart_client(headers: &HeaderMap) -> bool {
    headers.get("x-oh-sync").is_some_and(|v| v == "smart-v1")
}
async fn checkpoint(
    State(s): State<Shared>,
    Path(kind): Path<String>,
    headers: HeaderMap,
) -> Api<String> {
    // Legacy shortcuts expect a date or "new" and cannot interpret skip codes.
    if kind == "daily" && smart_client(&headers) {
        return s.svc.smart_check(&headers).await;
    }
    if !matches!(kind.as_str(), "daily" | "history") {
        return Err(Code::BAD_REQUEST);
    }
    Ok(s.svc.cursor(&kind).await)
}
async fn push(
    State(s): State<Shared>,
    Path(kind): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Api<&'static str> {
    if !matches!(kind.as_str(), "daily" | "history") {
        return Err(Code::BAD_REQUEST);
    }
    let stamp = headers
        .get("x-oh-time")
        .and_then(|v| v.to_str().ok())
        .ok_or(Code::BAD_REQUEST)?
        .to_owned();
    if stamp.len() != 19 || NaiveDateTime::parse_from_str(&stamp, "%Y-%m-%d %H:%M:%S").is_err() {
        return Err(Code::BAD_REQUEST);
    }
    tokio::spawn(async move { s.svc.import("json", body, Some((kind, stamp))).await })
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
}
async fn upload(State(s): State<Shared>, Path(ext): Path<String>, body: Body) -> Api<&'static str> {
    tokio::spawn(async move { s.svc.import(&ext, body, None).await })
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
}
async fn bridge_check() -> &'static str {
    "OH_BRIDGE_1"
}

async fn bridge_upload(
    State(s): State<Shared>,
    Json(batch): Json<engine::bridge::Batch>,
) -> Api<&'static str> {
    if !batch.valid() {
        return Err(Code::UNPROCESSABLE_ENTITY);
    }
    tokio::spawn(async move {
        let svc = &s.svc;
        let _guard = svc.writer.try_lock().map_err(|_| Code::CONFLICT)?;
        let root = svc.root.clone();
        let dirty = root.join("bridge/dirty");
        if batch.finish {
            if dirty.is_file() {
                svc.run(None).await?;
                fs::remove_file(dirty).await.map_err(io)?;
            }
            put(
                root.join("bridge.last"),
                chrono::Local::now()
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
                    .as_bytes(),
            )
            .await?;
        } else {
            tokio::task::spawn_blocking(move || engine::bridge::store(&root, batch))
                .await
                .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
                .map_err(|_| Code::INSUFFICIENT_STORAGE)?;
        }
        Ok("OH_OK")
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
}
async fn status(State(s): State<Shared>) -> Json<Value> {
    let svc = &s.svc;
    let scope = read(svc.root.join("scope.json")).await;
    let bridge_phase = svc
        .bridge_ticket
        .lock()
        .await
        .as_ref()
        .map(pairing::Ticket::phase);
    let bridge_last = fs::read_to_string(svc.root.join("bridge.last")).await.ok();
    let phase = svc.ticket.lock().await.as_ref().map(pairing::Ticket::phase);
    let event = svc.apple_event.lock().await.clone();
    let daily = svc.cursor("daily").await;
    let history = svc.cursor("history").await;
    let force = svc.apple_force.load(Ordering::Relaxed);
    let next = svc.receipt().await.and_then(|r| {
        let decision = r.decision(chrono::Utc::now().timestamp(), &daily, &history)?;
        Some(json!({"at":r.checked+APPLE_INTERVAL,"historyPending":decision=="OH_HISTORY"}))
    });
    Json(
        json!({"bridgePhase":bridge_phase,"bridgePaired":svc.root.join("bridge.sha256").is_file(),"bridgeLast":bridge_last,"bridgePending":svc.root.join("bridge/dirty").is_file(),"applePhase":phase,"appleEvent":event,"mcpIp":env::var("OH_MCP_IP").ok(),"daily":daily,"history":history,"appleNext":next,"appleForce":force,"paired":svc.root.join("upload.sha256").exists(),"address":pairing::address(svc.ingest),"local":!pairing::reachable(&pairing::address(svc.ingest)),"auto":svc.root.join("auto").exists(),"busy":svc.writer.try_lock().is_err(),"syncing":svc.coros_lock.try_lock().is_err(),"scope":scope,"coros":svc.last.lock().await.clone(),"progress":read(svc.root.join("coros/progress.json")).await,"stage":fs::read_to_string(svc.root.join("progress.txt")).await.unwrap_or_default()}),
    )
}
async fn control(
    State(s): State<Shared>,
    Path(action): Path<String>,
    Json(data): Json<Value>,
) -> Api<Json<Value>> {
    let svc = &s.svc;
    match action.as_str() {
        "login-start" | "login-finish" => {
            let _lock = svc.coros_lock.try_lock().map_err(|_| Code::CONFLICT)?;
            let g = gateway::Gateway::new()
                .await
                .map_err(|_| Code::BAD_GATEWAY)?;
            return g
                .login(action == "login-start")
                .await
                .map(Json)
                .map_err(|_| Code::BAD_GATEWAY);
        }
        "apple-now" => {
            if !svc.root.join("upload.sha256").is_file() {
                return Err(Code::CONFLICT);
            }
            svc.apple_force.store(true, Ordering::Relaxed);
        }
        "qr" | "bridge-qr" => return pairing::start(svc, action == "bridge-qr").await,
        "bridge-revoke" => {
            let mut lock = svc.bridge_ticket.lock().await;
            *lock = None;
            let p = svc.root.join("bridge.sha256");
            if p.exists() {
                fs::remove_file(p).await.map_err(io)?;
            }
        }
        "pair" => {
            let mut lock = svc.ticket.lock().await;
            *lock = None;
            *svc.apple_event.lock().await = None;
            let key = random();
            svc.apple_force.store(true, Ordering::Relaxed);
            put(
                svc.root.join("upload.sha256"),
                &Sha256::digest(key.as_bytes()),
            )
            .await?;
            return Ok(Json(json!({"key":key})));
        }
        "revoke" => {
            let mut lock = svc.ticket.lock().await;
            *lock = None;
            *svc.apple_event.lock().await = None;
            svc.apple_force.store(false, Ordering::Relaxed);
            let path = svc.root.join("upload.sha256");
            if path.exists() {
                fs::remove_file(path).await.map_err(io)?;
            }
        }
        "auto" => {
            let p = svc.root.join("auto");
            if data["enabled"] == true {
                put(p, b"1").await?;
            } else if p.exists() {
                fs::remove_file(p).await.map_err(io)?;
            }
        }
        "scope" => {
            let _w = svc.writer.lock().await;
            let path = svc.root.join("scope.json");
            let report = svc.root.join("report.json");
            if data.is_null() {
                if path.exists() {
                    fs::remove_file(path).await.map_err(io)?;
                }
                if report.exists() {
                    fs::remove_file(report).await.map_err(io)?;
                }
            } else {
                if !data["days"]
                    .as_u64()
                    .is_some_and(|d| (1..=366).contains(&d))
                    || !data["metrics"]
                        .as_array()
                        .is_some_and(|a| a.iter().all(Value::is_string))
                    || !data["workouts"].is_boolean()
                    || ["samples", "heartRate", "gps", "loads", "sleep"]
                        .iter()
                        .any(|k| data.get(*k).is_some_and(|v| !v.is_boolean()))
                    || (data["gps"] == true && data["samples"] != true)
                    || (data["samples"] == true && data["workouts"] != true)
                {
                    return Err(Code::BAD_REQUEST);
                }
                if report.exists() {
                    fs::remove_file(report).await.map_err(io)?;
                }
                put(path, &serde_json::to_vec(&data).unwrap()).await?;
            }
            svc.run(None).await?;
        }
        "rebuild" => {
            let _w = svc.writer.lock().await;
            svc.run(None).await?;
        }
        _ => {
            let id = data["id"].as_str().map(str::to_owned);
            tokio::spawn(async move { s.svc.coros(&action, id).await })
                .await
                .map_err(|_| Code::INTERNAL_SERVER_ERROR)??;
        }
    };
    Ok(Json(json!({"ok":true})))
}
async fn sleep(State(s): State<Shared>, Path(day): Path<String>) -> Api<Json<Value>> {
    chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d").map_err(|_| Code::BAD_REQUEST)?;
    let mut nights = read(s.svc.root.join("summary/sleep.json")).await;
    Ok(Json(
        nights.get_mut(&day).map(Value::take).unwrap_or(json!([])),
    ))
}
async fn heart_rate(State(s): State<Shared>, Path(raw): Path<String>) -> Api<Json<Value>> {
    let day = raw
        .parse::<chrono::NaiveDate>()
        .map_err(|_| Code::BAD_REQUEST)?;
    let points = engine::heart_rate(&s.svc.root, day).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        json!({"day":day,"columns":["timestampMs","bpm"],"points":points}),
    ))
}
async fn training(State(s): State<Shared>) -> Json<Value> {
    Json(read(s.svc.root.join("summary/training.json")).await)
}
pub(crate) async fn shortcut() -> Api<Response> {
    let bytes = &include_bytes!("../resources/OneHealth Web.shortcut")[..];
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"OneHealth Web.shortcut\"",
            ),
        ],
        bytes,
    )
        .into_response())
}
pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/heart-rate/{day}", get(heart_rate))
        .route("/api/training", get(training))
        .route("/api/training/track", post(crate::track::track))
        .route("/api/sleep/{day}", get(sleep))
        .route("/api/import/{ext}", post(upload))
        .route("/api/control/{action}", post(control))
        .route("/OneHealth.shortcut", get(shortcut))
}
