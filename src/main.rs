mod access;
mod clock;
mod config;
mod conversation;
mod coros;
mod engine;
mod eval;
mod fetch;
mod gateway;
mod guides;
mod library;
mod mcp;
mod monitor;
mod pairing;
mod plan;
mod profile;
mod research;
mod service;
mod stream;
mod track;
mod weather;
mod youtube;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{StatusCode as Code, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

type Error = Box<dyn std::error::Error>;
struct Config {
    svc: service::Service,
    login: Option<access::Login>,

    tls: bool,
    bind: SocketAddr,
    key: Option<String>,
    http: reqwest::Client,
    weather: weather::Cache,
    youtube: youtube::Cache,
    busy: tokio::sync::Semaphore,
    generation: std::sync::Mutex<Option<(String, std::sync::Arc<tokio::sync::Notify>)>>,
}
type Shared = Arc<Config>;
fn tls_config() -> Result<Option<TlsAcceptor>, Error> {
    let Some(dir) = env::var_os("OH_CERT_DIR") else {
        return Ok(None);
    };
    let dir = PathBuf::from(dir);
    let read = |name: &str| std::fs::File::open(dir.join(name)).map(std::io::BufReader::new);
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_pemfile::certs(&mut read("client-ca.pem")?) {
        roots.add(cert?)?
    }
    let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
        Arc::new(roots),
        Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
    )
    .build()?;
    let chain = rustls_pemfile::certs(&mut read("server.pem")?).collect::<Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut read("server-key.pem")?)?.ok_or("missing key")?;
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_client_cert_verifier(verifier)
    .with_single_cert(chain, key)?;
    Ok(Some(TlsAcceptor::from(Arc::new(cfg))))
}
fn valid_host(addr: SocketAddr, host: &str) -> bool {
    if env::var("OH_WEB_HOST")
        .is_ok_and(|custom| !custom.is_empty() && custom.eq_ignore_ascii_case(host))
    {
        return true;
    }
    let Ok(a) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    if host.contains('@') || a.port_u16().unwrap_or(80) != addr.port() {
        return false;
    }
    if a.host() == "localhost" {
        return addr.ip().is_loopback() || addr.ip().is_unspecified();
    }
    a.host()
        .trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| addr.ip().is_unspecified() || ip == addr.ip())
}
async fn guard(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let h = req.headers();
    let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    if !s.tls && !valid_host(s.bind, host) {
        return Code::FORBIDDEN.into_response();
    }
    if req.uri().path().starts_with("/api/") {
        if h.get("x-onehealth").and_then(|v| v.to_str().ok()) != Some("1") {
            return Code::FORBIDDEN.into_response();
        }
        if let Some(origin) = h.get("origin") {
            let scheme = if s.tls { "https" } else { "http" };
            if origin.to_str().ok() != Some(format!("{scheme}://{host}").as_str()) {
                return Code::FORBIDDEN.into_response();
            }
        }
    }
    let protected = req.uri().path().starts_with("/api/") && req.uri().path() != "/api/login";
    let mut res = if protected
        && let Some(auth) = &s.login
        && !auth.accepts(h).await
    {
        Code::UNAUTHORIZED.into_response()
    } else {
        next.run(req).await
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    h.insert("x-content-type-options", "nosniff".parse().unwrap());
    h.insert("referrer-policy", "no-referrer".parse().unwrap());
    h.insert("content-security-policy","default-src 'self'; connect-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'".parse().unwrap());
    res
}
async fn exercises_api(
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Json<Value> {
    if let Some(name) = q.get("q").filter(|s| !s.trim().is_empty()) {
        Json(guides::lookup_exercise(name))
    } else {
        Json(guides::exercise_catalog())
    }
}
async fn overview(State(s): State<Shared>) -> Result<Json<Value>, Code> {
    let bytes = tokio::fs::read(s.svc.summary())
        .await
        .map_err(|_| Code::NOT_FOUND)?;
    let mut v: Value = serde_json::from_slice(&bytes).map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
    if !v["daily"].is_object() || !v["workouts"].is_array() {
        return Err(Code::UNPROCESSABLE_ENTITY);
    }
    v["loads"] = serde_json::from_slice::<Value>(
        &tokio::fs::read(s.svc.summary().with_file_name("loads.json"))
            .await
            .unwrap_or_default(),
    )
    .unwrap_or_default();
    v["assistant"] = json!(s.key.is_some());
    v["mtls"] = json!(s.tls);
    v["tokenLogin"] = json!(s.login.is_some());
    v["updated"] = json!(
        tokio::fs::metadata(s.svc.summary())
            .await
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
    );
    Ok(Json(v))
}
#[derive(Deserialize)]
struct Chat {
    messages: Vec<Turn>,
}
#[derive(Deserialize, serde::Serialize)]
struct Turn {
    role: String,
    content: String,
}
fn payload(chat: Chat) -> Option<Value> {
    if chat.messages.is_empty() || chat.messages.len() > 17 || chat.messages.len() % 2 == 0 {
        return None;
    }
    for (n, m) in chat.messages.iter().enumerate() {
        if m.role != if n % 2 == 0 { "user" } else { "assistant" }
            || m.content.trim().is_empty()
            || m.content.len() > 48000
        {
            return None;
        }
    }
    Some(
        json!({"model":"deepseek-flash","input":chat.messages,"stream":false,
 "instructions":"你是 OneHealth 私人耐力与体能教练兼健康数据分析专家。以运动科学为依据、以真实训练进步为目标，给出明确、可执行的中文建议；同时严守数据诚实：按日期区分过去与现在，未提供信息不假定已知，样本缺失不代表零，区分 Apple Watch 健康数据与高驰训练数据，不得杜撰读数或医疗诊断，不用设备估值推断生理年龄。不能直接修改设备或日历，高驰写入须经用户在草案卡片确认。",
 "max_output_tokens":2048}),
    )
}
fn answer(v: &Value) -> Option<String> {
    if v["status"] != "completed" {
        return None;
    }
    let mut out = vec![];
    for item in v["output"].as_array()? {
        if item["type"] != "message" {
            continue;
        }
        for part in item["content"].as_array()? {
            if part["type"] == "output_text" {
                out.push(part["text"].as_str()?)
            }
        }
    }
    let text = out.join("\n");
    (!text.trim().is_empty()).then_some(text)
}
async fn asset(uri: axum::http::Uri) -> Response {
    let path = match uri.path() {
        p if p.ends_with('/') && !p.contains('.') => &p[..p.len() - 1],
        p => p,
    };
    match path {
        ""
        | "/overview"
        | "/metrics"
        | "/workouts"
        | "/workouts/detail"
        | "/assistant"
        | "/assistant/profile"
        | "/assistant/code"
        | "/assistant/monitors"
        | "/assistant/memory"
        | "/assistant/research"
        | "/data" => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            include_str!("../ui/index.html"),
        )
            .into_response(),
        "/favicon.ico" => (
            [(header::CONTENT_TYPE, "image/x-icon")],
            include_bytes!("../ui/favicon.ico").as_slice(),
        )
            .into_response(),
        "/favicon.svg" => (
            [(header::CONTENT_TYPE, "image/svg+xml")],
            include_bytes!("../ui/favicon.svg").as_slice(),
        )
            .into_response(),
        "/apple-touch-icon.png" => (
            [(header::CONTENT_TYPE, "image/png")],
            include_bytes!("../ui/apple-touch-icon.png").as_slice(),
        )
            .into_response(),
        "/app.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/app.js")),
        )
            .into_response(),
        "/Center.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/Center.js")),
        )
            .into_response(),
        "/Markdown.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/Markdown.js")),
        )
            .into_response(),
        "/CodeBlock.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/CodeBlock.js")),
        )
            .into_response(),
        "/AssistantUI.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/AssistantUI.js")),
        )
            .into_response(),
        "/Track.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/Track.js")),
        )
            .into_response(),
        "/icons.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/icons.js")),
        )
            .into_response(),
        "/react.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!(concat!(env!("OUT_DIR"), "/react.js")),
        )
            .into_response(),
        "/app.css" => (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            include_str!("../ui/src/style.css"),
        )
            .into_response(),
        _ => Code::NOT_FOUND.into_response(),
    }
}
fn main() -> Result<(), Error> {
    if env::args().nth(1).as_deref() == Some("--code-eval") {
        return eval::worker().map_err(|_| "calculation failed".into());
    }
    serve()
}
#[tokio::main]
async fn serve() -> Result<(), Error> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    if env::args().nth(1).as_deref() == Some("--mcp") {
        mcp::stdio(&service::Service::new()?.root).map_err(|_| "MCP stdio failed")?;
        return Ok(());
    }
    let tls = tls_config()?;
    let addr: SocketAddr = env::var("OH_BIND")
        .unwrap_or("127.0.0.1:8731".into())
        .parse()?;
    if tls.is_none() && !addr.ip().is_loopback() && env::var_os("OH_WEB_TOKEN").is_none() {
        eprintln!("HTTP 未启用身份认证，请仅在受信任的网络内使用。");
    }
    let svc = service::Service::new()?;
    let cfg = Arc::new(Config {
        login: access::Login::load(&svc.root)?,
        svc,

        tls: tls.is_some(),
        bind: addr,
        key: config::deepseek_key()?,
        http: reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(90))
            .build()?,
        weather: Default::default(),
        youtube: Default::default(),
        busy: tokio::sync::Semaphore::new(1),
        generation: Default::default(),
    });
    let listener = TcpListener::bind(addr).await?;
    service::init(cfg.clone()).await?;
    tokio::spawn(research::schedule(cfg.clone()));
    let repair_state = cfg.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            if monitor::repair(&repair_state).await.is_err() {
                eprintln!("监控自动修复暂未完成，已停用不合格版本");
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
    let app = Router::new()
        .merge(service::routes())
        .route(
            "/api/login",
            post(access::login).layer(DefaultBodyLimit::max(2048)),
        )
        .route("/api/logout", post(access::logout))
        .route("/api/overview", get(overview))
        .route(
            "/api/research",
            get(research::status).post(research::change),
        )
        .route("/api/weather", post(weather::forecast))
        .route("/api/assistant/modules", post(conversation::import_module))
        .route("/api/assistant/stop", post(conversation::stop))
        .route("/api/assistant/coros", post(conversation::coros))
        .route("/api/profile", get(profile::status).post(profile::update))
        .route("/api/exercises", get(exercises_api))
        .route("/api/youtube", get(youtube::endpoint))
        .route("/api/monitors", get(monitor::status).post(monitor::change))
        .route(
            "/api/assistant",
            get(conversation::history).post(conversation::send),
        )
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(128 * 1024))
        .layer(middleware::from_fn_with_state(cfg.clone(), guard))
        .with_state(cfg);
    println!(
        "OneHealth {}://{}",
        if tls.is_some() { "https" } else { "http" },
        addr
    );
    if let Some(acceptor) = tls {
        loop {
            let (socket, _) = listener.accept().await?;
            let acceptor = acceptor.clone();
            let app = app.clone();
            tokio::spawn(async move {
                if let Ok(Ok(stream)) =
                    tokio::time::timeout(Duration::from_secs(8), acceptor.accept(socket)).await
                {
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(app))
                        .await;
                }
            });
        }
    } else {
        axum::serve(listener, app).await?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn browser_routes() {
        for path in [
            "/",
            "/overview",
            "/metrics?days=30",
            "/workouts/",
            "/workouts/detail?workout=2026-01-01T00:00:00Z",
            "/assistant",
            "/assistant/profile",
            "/assistant/code",
            "/assistant/monitors",
            "/assistant/memory",
            "/assistant/research",
            "/data",
        ] {
            let res = asset(path.parse().unwrap()).await;
            assert_eq!(res.status(), Code::OK, "{path}");
            assert_eq!(
                res.headers()[header::CONTENT_TYPE],
                "text/html; charset=utf-8"
            );
        }
        for (path, mime) in [
            ("/Markdown.js", "text/javascript; charset=utf-8"),
            ("/CodeBlock.js", "text/javascript; charset=utf-8"),
            ("/favicon.ico?v=1", "image/x-icon"),
            ("/favicon.svg?v=1", "image/svg+xml"),
            ("/apple-touch-icon.png", "image/png"),
        ] {
            let res = asset(path.parse().unwrap()).await;
            assert_eq!(res.status(), Code::OK, "{path}");
            assert_eq!(res.headers()[header::CONTENT_TYPE], mime);
        }
        for path in [
            "/api/unknown",
            "/missing.js",
            "/app.js/",
            "/assistant/unknown",
        ] {
            assert_eq!(
                asset(path.parse().unwrap()).await.status(),
                Code::NOT_FOUND,
                "{path}"
            );
        }
    }
    #[test]
    fn guard_network() {
        assert!(valid_host("0.0.0.0:80".parse().unwrap(), "10.0.0.1"));
        assert!(valid_host(
            "10.0.0.1:8731".parse().unwrap(),
            "10.0.0.1:8731"
        ));
        assert!(!valid_host(
            "127.0.0.1:8731".parse().unwrap(),
            "example.org:8731"
        ));
        assert!(!valid_host(
            "10.0.0.1:8731".parse().unwrap(),
            "10.0.0.1:8732"
        ));
    }
    #[test]
    fn flash() {
        let c: Chat =
            serde_json::from_value(json!({"messages":[{"role":"user","content":"hello"}]}))
                .unwrap();
        let p = payload(c).unwrap();
        assert_eq!(p["model"], "deepseek-flash");
        assert_eq!(p["input"][0]["content"], "hello");
        assert!(
            payload(Chat {
                messages: vec![Turn {
                    role: "system".into(),
                    content: "bad".into()
                }]
            })
            .is_none()
        );
        let result = json!({"status":"completed","output":[{"type":"reasoning"},{"type":"message","content":[{"type":"output_text","text":"ok"}]}]});
        assert_eq!(answer(&result).as_deref(), Some("ok"));
        assert!(answer(&json!({"status":"incomplete"})).is_none());
    }
}
