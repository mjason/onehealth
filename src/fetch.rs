// Interactive Boa workers have a fresh HTTP client, never the server's authenticated clients.
use anyhow::{Context as _, Result, ensure};
use boa_engine::{Context, JsNativeError, JsValue, NativeFunction, Source, js_string};
use reqwest::{Method, Url, header};
use serde_json::{Value, json};
use std::{cell::RefCell, net::IpAddr, time::Duration};

thread_local! {
    static VISITS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
pub fn visits() -> Vec<String> {
    VISITS.take()
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..20).contains(&b))
                || (a == 192 && (b == 0 || b == 88 && c == 99))
                || v.octets() == [168, 63, 129, 16])
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..0x4000).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && !(a == 0x3fff && b < 0x1000)
        }
    }
}

// Some VPN resolvers route public names through synthetic benchmark addresses.
// Only accept this mapping for named HTTPS origins with certificate verification.
fn destination(url: &Url, ip: IpAddr) -> bool {
    public(ip)
        || (url.scheme() == "https"
            && url
                .domain()
                .is_some_and(|d| d.contains('.') && !d.ends_with(".local"))
            && matches!(ip,IpAddr::V4(v) if matches!(v.octets(),[198,18|19,_,_])))
}
async fn request(input: Value) -> Result<Value> {
    let mut url = Url::parse(input["url"].as_str().context("URL")?)?;
    let mut method = Method::from_bytes(input["method"].as_str().context("method")?.as_bytes())?;
    ensure!(
        !matches!(method, Method::CONNECT | Method::TRACE) && method.as_str() != "TRACK",
        "method"
    );
    let mut body = input["body"].as_str();
    ensure!(
        body.is_none() || !matches!(method, Method::GET | Method::HEAD),
        "GET/HEAD 不能携带请求体"
    );
    let mut headers = header::HeaderMap::new();
    for (k, v) in input["headers"].as_object().context("headers")? {
        let key = header::HeaderName::from_bytes(k.as_bytes())?;
        if !matches!(
            key.as_str(),
            "host"
                | "content-length"
                | "transfer-encoding"
                | "connection"
                | "proxy-authorization"
                | "cookie"
                | "upgrade"
        ) {
            headers.insert(
                key,
                header::HeaderValue::from_str(v.as_str().context("header")?)?,
            );
        }
    }
    for hop in 0..=5 {
        ensure!(
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none(),
            "仅支持 HTTP 和 HTTPS"
        );
        let host = url.host_str().context("host")?.trim_matches(['[', ']']);
        let port = url.port_or_known_default().context("port")?;
        // Resolve once, check every address, then pin that exact lookup, including after redirects.
        let addresses: Vec<_> = tokio::net::lookup_host((host, port)).await?.collect();
        ensure!(
            !addresses.is_empty() && addresses.iter().all(|a| destination(&url, a.ip())),
            "仅允许公网地址"
        );
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(host, &addresses)
            .build()?;
        let mut req = client
            .request(method.clone(), url.clone())
            .headers(headers.clone());
        if let Some(text) = body {
            req = req.body(text.to_owned())
        }
        VISITS.with_borrow_mut(|v| v.push(url.origin().ascii_serialization()));
        let mut response = req.send().await.context("HTTP 请求失败")?;
        let status = response.status();
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308)
            && let Some(dest) = response.headers().get(header::LOCATION)
        {
            match input["redirect"].as_str() {
                Some("error") => anyhow::bail!("拒绝重定向"),
                Some("manual") => (),
                _ => {
                    let next = url.join(dest.to_str()?)?;
                    if (status.as_u16() == 303 && method != Method::HEAD)
                        || (matches!(status.as_u16(), 301 | 302) && method == Method::POST)
                    {
                        method = Method::GET;
                        body = None;
                        headers.remove(header::CONTENT_TYPE);
                    }
                    if next.origin() != url.origin() {
                        headers.clear();
                        ensure!(body.is_none(), "请直接请求目标站点");
                    }
                    url = next;
                    continue;
                }
            }
        }
        let map = response
            .headers()
            .iter()
            .filter(|(k, _)| k.as_str() != "set-cookie")
            .filter_map(|(k, v)| Some((k.to_string(), json!(v.to_str().ok()?))))
            .collect::<serde_json::Map<_, _>>();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 2 * 1024 * 1024,
                "响应超过 2 MiB"
            );
            bytes.extend_from_slice(&chunk);
        }
        return Ok(
            json!({"url":url.as_str(),"redirected":hop>0,"status":status.as_u16(),"statusText":status.canonical_reason().unwrap_or(""),"headers":map,"body":String::from_utf8_lossy(&bytes)}),
        );
    }
    anyhow::bail!("重定向过多")
}

fn send(input: Value) -> Result<Value> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async { tokio::time::timeout(Duration::from_secs(9), request(input)).await? })
}

pub fn install(ctx: &mut Context) -> boa_engine::JsResult<()> {
    ctx.register_global_builtin_callable(
        js_string!("__request"),
        1,
        NativeFunction::from_fn_ptr(|_, args, ctx| {
            let input = args
                .first()
                .ok_or_else(|| JsNativeError::typ().with_message("request"))?
                .to_json(ctx)?
                .unwrap_or_default();
            let result =
                send(input).map_err(|e| JsNativeError::typ().with_message(e.to_string()))?;
            JsValue::from_json(&result, ctx)
        }),
    )?;
    ctx.eval(Source::from_bytes(
        r#"
        class Headers {
          constructor(init={}) {
            this.valuesMap=Object.create(null);
            const pairs=init instanceof Headers||Array.isArray(init)?init:Object.entries(init);
            for(const [k,v] of pairs)this.append(k,v);
          }
          get(k){return this.valuesMap[String(k).toLowerCase()]??null}
          has(k){return this.get(k)!==null}
          set(k,v){this.valuesMap[String(k).toLowerCase()]=String(v).trim()}
          append(k,v){this.set(k,this.has(k)?this.get(k)+', '+v:v)}
          delete(k){delete this.valuesMap[String(k).toLowerCase()]}
          entries(){return Object.entries(this.valuesMap)[Symbol.iterator]()}
          [Symbol.iterator](){return this.entries()}
          forEach(f){for(const [k,v] of this)f(v,k,this)}
        }
        globalThis.fetch=async function fetch(url,init={}){
          const result=__request({url:String(url),method:String(init.method||'GET').toUpperCase(),
            redirect:init.redirect||'follow',headers:Object.fromEntries(new Headers(init.headers)),
            body:init.body==null?null:String(init.body)});
          const {body,...meta}=result;
          let used=false;
          return {...meta,ok:meta.status>=200&&meta.status<300,headers:new Headers(meta.headers),
            get bodyUsed(){return used},
            async text(){if(used)throw new TypeError('响应已读取');used=true;return body},
            async json(){return JSON.parse(await this.text())}};
        }
    "#,
    ))?;
    Ok(())
}

#[test]
fn address_scope() {
    let proxy = "198.18.7.75".parse().unwrap();
    assert!(destination(
        &Url::parse("https://example.org").unwrap(),
        proxy
    ));
    assert!(!destination(
        &Url::parse("https://198.18.7.75").unwrap(),
        proxy
    ));
    for ip in [
        "127.0.0.1",
        "192.168.1.42",
        "::ffff:127.0.0.1",
        "::1",
        "169.254.169.254",
        "fd00::1",
        "100.64.0.1",
    ] {
        assert!(!public(ip.parse().unwrap()))
    }
    for ip in ["1.1.1.1", "2606:4700:4700::1111"] {
        assert!(public(ip.parse().unwrap()))
    }
}
