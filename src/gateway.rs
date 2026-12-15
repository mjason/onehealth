use crate::{
    engine::{get, save},
    service::random,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use reqwest::{Client, Url};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, path::PathBuf};
const CALLBACK: &str = "http://127.0.0.1:43123/callback";
const SCOPE: &str = "openid offline_access mcp.tools";
const NAME: &str = "OneHealth";
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .context("missing field")
}
pub struct Gateway {
    client: Client,
    base: String,
    auth: PathBuf,
    pending: PathBuf,
}
impl Gateway {
    pub async fn new() -> Result<Self> {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(120))
            .build()?;
        let parent =
            PathBuf::from(env::var_os("HOME").context("HOME")?).join(".coros-mcp-skill-gateway-ts");
        let region = match env::var("OH_COROS_REGION") {
            Ok(r) => r,
            Err(_) => {
                let existing = ["cn", "eu", "us", "global"]
                    .into_iter()
                    .filter(|r| {
                        parent
                            .join(if *r == "global" { "mcp-coros-com" } else { *r })
                            .join("token.json")
                            .is_file()
                    })
                    .collect::<Vec<_>>();
                if existing.len() == 1 {
                    existing[0].to_owned()
                } else {
                    let meta: Value = client
                        .get("https://mcp.coros.com/.well-known/openid-configuration")
                        .send()
                        .await?
                        .error_for_status()?
                        .json()
                        .await?;
                    match field(&meta, "issuer")?.trim_end_matches('/') {
                        "https://mcpcn.coros.com" => "cn",
                        "https://mcpeu.coros.com" => "eu",
                        "https://mcpus.coros.com" => "us",
                        "https://mcp.coros.com" => "global",
                        _ => anyhow::bail!("issuer"),
                    }
                    .to_owned()
                }
            }
        };
        ensure!(matches!(region.as_str(), "cn" | "eu" | "us" | "global"));
        let key = if region == "global" {
            "mcp-coros-com"
        } else {
            region.as_str()
        };
        let base = format!(
            "https://mcp{}.coros.com",
            if region == "global" { "" } else { &region }
        );
        let dir = parent.join(key);
        Ok(Self {
            client,
            base,
            auth: dir.join("token.json"),
            pending: dir.join("onehealth-login.json"),
        })
    }
    pub async fn login(&self, start: bool) -> Result<Value> {
        let sessions = format!("{}/api/v1/cli/login-sessions", self.base);
        if start {
            let reg:Value=self.client.post(format!("{}/connect/register",self.base)).json(&json!({"client_name":NAME,"redirect_uris":[CALLBACK],"grant_types":["authorization_code","refresh_token"],"response_types":["code"],"scope":SCOPE,"token_endpoint_auth_method":"none"})).send().await?.error_for_status()?.json().await?;
            let id = field(&reg, "client_id")?;
            let mut s: Value = self
                .client
                .post(sessions)
                .json(&json!({"clientId":id}))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            let url = Url::parse(field(&s, "loginUrl")?)?;
            ensure!(
                url.scheme() == "https"
                    && url
                        .host_str()
                        .is_some_and(|h| h.ends_with(".coros.com") || h.ends_with(".coros.com.cn"))
            );
            s["client_id"] = json!(id);
            s["state"] = json!(random());
            s["verifier"] = json!(random());
            save(&self.pending, &s)?;
            return Ok(json!({"url":url.as_str()}));
        }
        let s = get(&self.pending)?;
        let ticket: Value = self
            .client
            .post(format!("{sessions}/{}/claim", field(&s, "sessionId")?))
            .header("X-Poll-Token", field(&s, "pollToken")?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let id = field(&s, "client_id")?;
        let state = field(&s, "state")?;
        let verifier = field(&s, "verifier")?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let reply = self
            .client
            .get(format!("{}/oauth2/authorize", self.base))
            .query(&[
                ("response_type", "code"),
                ("client_id", id),
                ("redirect_uri", CALLBACK),
                ("scope", SCOPE),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("resource", &format!("{}/mcp", self.base)),
                ("state", state),
                ("login_ticket", field(&ticket, "loginTicket")?),
            ])
            .send()
            .await?;
        let callback = Url::parse(
            reply
                .headers()
                .get("location")
                .context("redirect")?
                .to_str()?,
        )?;
        ensure!(
            callback.as_str().starts_with(&format!("{CALLBACK}?"))
                && callback
                    .query_pairs()
                    .any(|(k, v)| k == "state" && v == state)
        );
        let code = callback
            .query_pairs()
            .find(|(k, _)| k == "code")
            .context("code")?
            .1;
        self.exchange(
            id,
            &[
                ("grant_type", "authorization_code"),
                ("client_id", id),
                ("code", &code),
                ("redirect_uri", CALLBACK),
                ("code_verifier", verifier),
            ],
        )
        .await?;
        std::fs::remove_file(&self.pending)?;
        Ok(json!({"ok":true}))
    }
    async fn exchange(&self, id: &str, params: &[(&str, &str)]) -> Result<Value> {
        let mut v: Value = self
            .client
            .post(format!("{}/oauth2/token", self.base))
            .form(params)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        field(&v, "access_token")?;
        field(&v, "refresh_token")?;
        v["client_id"] = json!(id);
        v["expires_at_epoch"] =
            json!(Utc::now().timestamp() + v["expires_in"].as_i64().unwrap_or(3600));
        save(&self.auth, &v)?;
        Ok(v)
    }
    pub fn identity(&self) -> Result<String> {
        Ok(format!(
            "{}-{}",
            self.base,
            field(&get(&self.auth)?, "client_id")?
        ))
    }
    async fn request(&self, name: &str, args: &Value) -> Result<Value> {
        let mut v = get(&self.auth)?;
        if v["expires_at_epoch"].as_i64().unwrap_or(0) <= Utc::now().timestamp() + 60 {
            let id = field(&v, "client_id")?;
            v = self
                .exchange(
                    id,
                    &[
                        ("grant_type", "refresh_token"),
                        ("client_id", id),
                        ("refresh_token", field(&v, "refresh_token")?),
                    ],
                )
                .await?;
        }
        let mut result = Value::Null;
        for (id, method, params) in [
            (
                1,
                "initialize",
                json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":NAME,"version":"1.0.0"}}),
            ),
            (2, "tools/call", json!({"name":name,"arguments":args})),
        ] {
            let body = self
                .client
                .post(format!("{}/mcp", self.base))
                .bearer_auth(field(&v, "access_token")?)
                .header("Accept", "application/json, text/event-stream")
                .json(&json!({"id":id,"method":method,"params":params,"jsonrpc":"2.0"}))
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            let rpc: Value = serde_json::from_str(&body).or_else(|_| {
                serde_json::from_str(
                    body.lines()
                        .find_map(|l| l.strip_prefix("data:"))
                        .unwrap_or(""),
                )
            })?;
            ensure!(rpc["error"].is_null());
            result = rpc["result"].clone();
        }
        Ok(result)
    }
    pub async fn fit(&self, args: &Value) -> Result<Vec<u8>> {
        let result = self.request("downloadActivityFitFiles", args).await?;
        let items = result["content"].as_array().context("fit response")?;
        let data = items
            .iter()
            .find_map(|v| v["resource"]["blob"].as_str())
            .context("no fit")?;
        ensure!(data.len() <= 24 * 1024 * 1024);
        Ok(base64::engine::general_purpose::STANDARD.decode(data)?)
    }
    pub async fn call(&self, name: &str, args: &Value) -> Result<String> {
        let result = self.request(name, args).await?;
        let text = result["content"]
            .as_array()
            .context("gateway")?
            .iter()
            .filter_map(|item| item["text"].as_str())
            .map(|s| serde_json::from_str::<String>(s).unwrap_or_else(|_| s.into()))
            .collect::<Vec<_>>()
            .join("\n");
        let lower = text.trim().to_lowercase();
        if result["isError"] == true
            || lower.is_empty()
            || ["coros api error", "error:", "failed to", "unauthorized"]
                .iter()
                .any(|p| lower.starts_with(p))
        {
            anyhow::bail!(if lower.contains("generating activity details") {
                "generating"
            } else if lower.contains("out of range") {
                "range"
            } else {
                "gateway"
            })
        }
        Ok(text)
    }
}
