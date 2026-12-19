use super::*;
use axum::response::Html;
use qrcodegen::{QrCode, QrCodeEcc};
use sha2::{Digest, Sha256};
use std::time::Instant;
use subtle::ConstantTimeEq;

pub struct Ticket {
    digest: [u8; 32],
    until: Instant,
    claimed: bool,
}
impl Ticket {
    pub fn valid(&self, key: &str, claimed: bool) -> bool {
        self.claimed == claimed
            && self.until > Instant::now()
            && key.len() == 64
            && bool::from(self.digest.ct_eq(&Sha256::digest(key.as_bytes())))
    }
    pub fn phase(&self) -> &'static str {
        if self.until <= Instant::now() {
            "expired"
        } else if self.claimed {
            "claimed"
        } else {
            "scan"
        }
    }
    fn new(key: &str, claimed: bool) -> Self {
        Self {
            digest: Sha256::digest(key.as_bytes()).into(),
            until: Instant::now() + Duration::from_secs(if claimed { 900 } else { 300 }),
            claimed,
        }
    }
}
pub fn address(ingest: SocketAddr) -> String {
    env::var("OH_UPLOAD_URL")
        .unwrap_or_else(|_| format!("http://{ingest}/apple"))
        .trim_end_matches('/')
        .to_string()
}
pub fn reachable(addr: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(addr) else {
        return false;
    };
    matches!(u.scheme(), "http" | "https")
        && u.path().ends_with("/apple")
        && u.username().is_empty()
        && u.password().is_none()
        && u.query().is_none()
        && u.fragment().is_none()
        && !addr.contains('|')
        && u.host_str().is_some_and(|host| {
            let h = host.trim_matches(['[', ']']);
            !h.eq_ignore_ascii_case("localhost")
                && !h
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified() || ip.is_multicast())
        })
}
pub async fn start(svc: &service::Service, bridge: bool) -> Result<Json<Value>, Code> {
    let addr = address(svc.ingest);
    if !reachable(&addr) {
        return Err(Code::BAD_REQUEST);
    }
    let nonce = service::random();
    let route = if bridge { "bridge" } else { "install" };
    let url = format!("{addr}/{route}#{nonce}");
    let qr = QrCode::encode_text(&url, QrCodeEcc::Medium).map_err(|_| Code::BAD_REQUEST)?;
    let mut path = String::new();
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                path.push_str(&format!("M{} {}h1v1h-1z", x + 4, y + 4));
            }
        }
    }
    if bridge {
        *svc.bridge_ticket.lock().await = Some(Ticket::new(&nonce, false));
    } else {
        *svc.ticket.lock().await = Some(Ticket::new(&nonce, false));
        *svc.apple_event.lock().await = None;
    }
    Ok(Json(json!({"qr":path,"size":qr.size()+8,"url":url})))
}
async fn claim(State(s): State<Shared>, Json(body): Json<Value>) -> Result<Json<Value>, Code> {
    let mut lock = s.svc.ticket.lock().await;
    if !lock
        .as_ref()
        .is_some_and(|t| t.valid(body["nonce"].as_str().unwrap_or(""), false))
    {
        return Err(Code::GONE);
    }
    let token = service::random();
    *lock = Some(Ticket::new(&token, true));
    *s.svc.apple_event.lock().await = None;
    Ok(Json(
        json!({"config":format!("{}|{token}",address(s.svc.ingest))}),
    ))
}
async fn bridge_claim(
    State(s): State<Shared>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Code> {
    let mut lock = s.svc.bridge_ticket.lock().await;
    if !lock
        .as_ref()
        .is_some_and(|t| t.valid(body["nonce"].as_str().unwrap_or(""), false))
    {
        return Err(Code::GONE);
    }
    let token = service::random();
    *lock = Some(Ticket::new(&token, true));
    Ok(Json(json!({"token":token})))
}
pub fn routes() -> Router<Shared> {
    Router::new().route("/apple/bridge-pair",post(bridge_claim)).route("/apple/install",get(async||Html(include_str!("../ui/install.html"))).post(claim))
 .route("/apple/OneHealth.shortcut",get(service::shortcut))
 .layer(DefaultBodyLimit::max(1024))
 .layer(middleware::map_response(|mut res:Response| async move{
 let h=res.headers_mut();
 h.insert(header::CACHE_CONTROL,"no-store".parse().unwrap());
 h.insert("referrer-policy","no-referrer".parse().unwrap());
 h.insert("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'".parse().unwrap());
 res
 }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ticket_scope() {
        let key = service::random();
        let mut t = Ticket::new(&key, false);
        assert!(t.valid(&key, false));
        assert!(!t.valid(&key, true));
        assert!(!t.valid(&service::random(), false));
        t.until = Instant::now();
        assert!(!t.valid(&key, false));
        assert!(reachable("http://10.0.0.3:8732/apple"));
        for url in [
            "http://127.0.0.1:8732/apple",
            "http://[::1]/apple",
            "http://localhost/apple",
            "https://vpn.test/apple?token=bad",
        ] {
            assert!(!reachable(url))
        }
    }
}
