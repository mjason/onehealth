use super::*;
use axum::http::HeaderMap;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path, time::Instant};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;

const COOKIE: &str = "__Host-onehealth";
const TTL: i64 = 30 * 86400;
type Sessions = BTreeMap<String, i64>;
pub struct Login {
    secret: [u8; 32],
    sessions: Mutex<Sessions>,
    failures: Mutex<Vec<Instant>>,
}
fn validate(token: &str) -> Result<[u8; 32], Error> {
    if !(32..=512).contains(&token.len()) || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("OH_WEB_TOKEN must be 32-512 printable ASCII characters without spaces".into());
    }
    Ok(Sha256::digest(token.as_bytes()).into())
}
impl Login {
    pub fn load(root: &Path) -> Result<Option<Self>, Error> {
        let secret = match env::var("OH_WEB_TOKEN") {
            Ok(t) => validate(&t)?,
            Err(env::VarError::NotPresent) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let file = root.join("web-sessions.json");
        let sessions = if file.try_exists()? {
            serde_json::from_slice(&std::fs::read(file)?)?
        } else {
            Sessions::new()
        };
        Ok(Some(Self {
            secret,
            sessions: Mutex::new(sessions),
            failures: Mutex::new(vec![]),
        }))
    }
    fn key(&self, id: &str) -> String {
        format!(
            "{:x}",
            Sha256::new()
                .chain_update(self.secret)
                .chain_update(id.as_bytes())
                .finalize()
        )
    }
    fn cookie(&self, headers: &HeaderMap) -> Option<String> {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|h| h.to_str().ok())
            .flat_map(|s| s.split(';'))
            .filter_map(|p| p.trim().split_once('='))
            .find(|(k, v)| {
                *k == COOKIE && v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())
            })
            .map(|(_, id)| self.key(id))
    }
    pub async fn accepts(&self, h: &HeaderMap) -> bool {
        let Some(key) = self.cookie(h) else {
            return false;
        };
        self.sessions
            .lock()
            .await
            .get(&key)
            .is_some_and(|until| *until > chrono::Utc::now().timestamp())
    }
    async fn change(&self, root: &Path, h: &HeaderMap, new: Option<&str>) -> Result<(), Code> {
        let now = chrono::Utc::now().timestamp();
        let mut store = self.sessions.lock().await;
        let mut next = store.clone();
        next.retain(|_, v| *v > now);
        if let Some(old) = self.cookie(h) {
            next.remove(&old);
        }
        if let Some(id) = new {
            if next.len() >= 64
                && let Some(key) = next.iter().min_by_key(|(_, v)| *v).map(|(k, _)| k.clone())
            {
                next.remove(&key);
            }
            next.insert(self.key(id), now + TTL);
        }
        engine::save(&root.join("web-sessions.json"), &next)
            .map_err(|_| Code::INSUFFICIENT_STORAGE)?;
        *store = next;
        Ok(())
    }
}
fn response(id: &str, seconds: i64) -> Response {
    (
        [(
            header::SET_COOKIE,
            format!("{COOKIE}={id}; Path=/; Max-Age={seconds}; Secure; HttpOnly; SameSite=Strict"),
        )],
        Json(json!({"ok":true})),
    )
        .into_response()
}
#[derive(Deserialize)]
pub struct Credentials {
    token: String,
}
pub async fn login(
    State(s): State<Shared>,
    h: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<Response, Code> {
    let auth = s.login.as_ref().ok_or(Code::NOT_FOUND)?;
    let mut errors = auth.failures.lock().await;
    errors.retain(|t| t.elapsed() < Duration::from_secs(60));
    if errors.len() >= 10 {
        return Err(Code::TOO_MANY_REQUESTS);
    }
    if !bool::from(auth.secret.ct_eq(&Sha256::digest(c.token.as_bytes()))) {
        errors.push(Instant::now());
        return Err(Code::UNAUTHORIZED);
    }
    errors.clear();
    drop(errors);
    let id = service::random();
    auth.change(&s.svc.root, &h, Some(&id)).await?;
    Ok(response(&id, TTL))
}
pub async fn logout(State(s): State<Shared>, h: HeaderMap) -> Result<Response, Code> {
    let auth = s.login.as_ref().ok_or(Code::NOT_FOUND)?;
    auth.change(&s.svc.root, &h, None).await?;
    Ok(response("", 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn lifecycle() {
        let root = env::temp_dir().join(service::random());
        let mut auth = Login {
            secret: validate(&service::random()).unwrap(),
            sessions: Mutex::new(Sessions::new()),
            failures: Mutex::new(vec![]),
        };
        let id = service::random();
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            format!("other=1; {COOKIE}={id}").parse().unwrap(),
        );
        assert!(!auth.accepts(&h).await);
        auth.change(&root, &h, Some(&id)).await.unwrap();
        assert!(auth.accepts(&h).await);
        assert!(
            !std::fs::read_to_string(root.join("web-sessions.json"))
                .unwrap()
                .contains(&id)
        );
        let original = auth.secret;
        auth.secret = validate(&service::random()).unwrap();
        assert!(!auth.accepts(&h).await);
        auth.secret = original;
        auth.change(&root, &h, None).await.unwrap();
        assert!(!auth.accepts(&h).await);
        std::fs::remove_file(root.join("web-sessions.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
