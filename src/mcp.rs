use super::*;
use anyhow::{Result, ensure};
use chrono::{DateTime, Local, NaiveDate};
pub fn filter(
    scope: &Value,
    daily: &Value,
    units: &Value,
    workouts: &Value,
    end: NaiveDate,
    days: i64,
) -> Result<(Value, Value, Value)> {
    let span = scope["days"].as_i64().unwrap_or_default();
    ensure!((1..=366).contains(&span) && (1..=366).contains(&days));
    let names = scope["metrics"]
        .as_array()
        .ok_or(anyhow::anyhow!("metrics"))?;
    let today = Local::now().date_naive();
    let first =
        (today - chrono::Duration::days(span - 1)).max(end - chrono::Duration::days(days - 1));
    let valid = |d: NaiveDate| d >= first && d <= end && d <= today;
    let only = |row: &Value| {
        let mut r = json!({});
        for k in names.iter().filter_map(Value::as_str) {
            if !row[k].is_null() {
                r[k] = row[k].clone()
            }
        }
        r
    };
    let mut data = json!({});
    if let Some(rows) = daily.as_object() {
        for (k, r) in rows {
            if k.parse::<NaiveDate>().is_ok_and(valid) {
                let row = only(r);
                if row != json!({}) {
                    data[k] = row
                }
            }
        }
    }
    let mut list = vec![];
    if scope["workouts"] == true
        && let Some(ws) = workouts.as_array()
    {
        for w in ws {
            if let Some(t) = w["start"]
                .as_str()
                .and_then(|x| DateTime::parse_from_rfc3339(x).ok())
                && valid(t.with_timezone(&Local).date_naive())
                && (t <= Local::now() || w["dateOnly"] == true)
            {
                list.push(w)
            }
        }
    }
    Ok((data, only(units), json!(list)))
}
use crate::engine::get;
use std::path::Path;
use subtle::ConstantTimeEq;
const TOOLS: [(&str, &str); 4] = [
    (
        "metric_catalog",
        "查询已授权指标的名称、单位、覆盖日期与训练数量",
    ),
    ("daily_metrics", "查询指定时间内的 Apple Watch 每日健康指标"),
    ("workouts", "查询授权范围内的训练摘要"),
    ("metric_trend", "统计单项指标的每日值、平均值和范围"),
];
fn list() -> Value {
    json!(TOOLS.map(|(name,description)|{
 let mut properties=json!({"days":{"type":"integer","minimum":1,"maximum":366,"default":14},"end":{"type":"string","format":"date"}});
 let mut required=vec![];
 if name=="metric_trend"{properties["metric"]=json!({"type":"string"});required.push("metric")}
 if name=="daily_metrics"{properties["metrics"]=json!({"type":"array","items":{"type":"string"},"maxItems":50})}
 json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required},"annotations":{"readOnlyHint":true,"destructiveHint":false}})
 }))
}
fn query(root: &Path, p: &Value) -> Result<Value> {
    let report = get(&root.join("report.json"))?;
    let scope = &report["scope"];
    let a = &p["arguments"];
    let today = Local::now().date_naive();
    let end = a["end"]
        .as_str()
        .map(str::parse::<NaiveDate>)
        .transpose()?
        .unwrap_or(today);
    let days = a["days"].as_i64().unwrap_or(14);
    let (mut data, units, workouts) = filter(
        scope,
        &report["daily"],
        &report["units"],
        &report["workouts"],
        end,
        days,
    )?;
    let mut out = json!({"generated":report["generated"],"timezone":report["timezone"],"start":end-chrono::Duration::days(days-1),"end":end,"sharedFrom":today-chrono::Duration::days(scope["days"].as_i64().unwrap()-1)});
    let points = |key: &str| -> Vec<Value> {
        data.as_object()
            .unwrap()
            .iter()
            .filter_map(|(d, r)| Some(json!({"day":d,"value":r[key].as_f64()?})))
            .collect()
    };
    match p["name"].as_str().unwrap_or("") {
        "metric_catalog" => {
            out["metrics"]=json!(scope["metrics"].as_array().unwrap().iter().filter_map(Value::as_str).map(|k|{let values=points(k);json!({"name":k,"unit":units[k],"count":values.len(),"first":values.first().map(|v|&v["day"]),"last":values.last().map(|v|&v["day"])})}).collect::<Vec<_>>());
            out["workoutsAllowed"] = scope["workouts"].clone();
            out["workoutCount"] = json!(workouts.as_array().unwrap().len())
        }
        "workouts" => out["workouts"] = workouts,
        "daily_metrics" => {
            if let Some(keys) = a["metrics"].as_array() {
                for row in data.as_object_mut().unwrap().values_mut() {
                    row.as_object_mut()
                        .unwrap()
                        .retain(|k, _| keys.iter().any(|x| x == k))
                }
            }
            out["daily"] = data;
            out["units"] = units
        }
        "metric_trend" => {
            let k = a["metric"].as_str().ok_or(anyhow::anyhow!("metric"))?;
            let v = points(k);
            let values = v
                .iter()
                .filter_map(|x| x["value"].as_f64())
                .collect::<Vec<_>>();
            out["metric"] = json!(k);
            out["unit"] = units[k].clone();
            out["points"] = json!(v);
            out["count"] = json!(values.len());
            if !values.is_empty() {
                out["mean"] = json!(values.iter().sum::<f64>() / values.len() as f64);
                out["min"] = json!(values.iter().copied().reduce(f64::min));
                out["max"] = json!(values.iter().copied().reduce(f64::max))
            }
        }
        _ => anyhow::bail!("tool"),
    }
    Ok(out)
}
fn rpc(root: &Path, msg: Value) -> Option<Value> {
    let id = msg.get("id")?;
    let result = match msg["method"].as_str()? {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","serverInfo":{"name":"onehealth","version":env!("CARGO_PKG_VERSION")},"capabilities":{"tools":{}}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":list()}),
        "tools/call" => {
            let res = query(root, &msg["params"]);
            let failed = res.is_err();
            json!({"isError":failed,"content":[{"type":"text","text":res.map(|v|v.to_string()).unwrap_or_else(|_|"请检查查询参数和数据中心共享范围".to_owned())}]})
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn stdio(root: &Path) -> Result<()> {
    for line in std::io::stdin().lines() {
        if let Some(reply) = rpc(root, serde_json::from_str(&line?)?) {
            println!("{reply}")
        }
    }
    Ok(())
}
pub async fn listen(root: PathBuf, ip: String, token: String) -> Result<()> {
    let ip = ip.parse::<std::net::Ipv4Addr>()?;
    let [a, b, _, _] = ip.octets();
    ensure!(
        (ip.is_loopback() || ip.is_private() || a == 100 && (64..=127).contains(&b))
            && token.len() >= 32
    );
    let listener = TcpListener::bind((ip, 8765)).await?;
    let app = Router::new().route(
        "/mcp",
        post(
            move |headers: axum::http::HeaderMap, Json(msg): Json<Value>| async move {
                let auth = headers
                    .get("authorization")
                    .map(|h| h.as_bytes())
                    .unwrap_or_default();
                if headers.contains_key("origin")
                    || headers.get("host").and_then(|h| h.to_str().ok())
                        != Some(format!("{ip}:8765").as_str())
                    || !bool::from(auth.ct_eq(format!("Bearer {token}").as_bytes()))
                {
                    return Code::FORBIDDEN.into_response();
                }
                match rpc(&root, msg) {
                    Some(v) => Json(v).into_response(),
                    None => Code::ACCEPTED.into_response(),
                }
            },
        ),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limited_scope() {
        let today = Local::now().date_naive();
        let old = today - chrono::Duration::days(12);
        let data = json!({today.to_string():{"睡眠":7,"体重":60},old.to_string():{"睡眠":6}});
        let (d, u, w) = filter(
            &json!({"metrics":["睡眠"],"days":7,"workouts":false}),
            &data,
            &json!({"睡眠":"h","体重":"kg"}),
            &json!([{"start":Local::now()}]),
            today,
            30,
        )
        .unwrap();
        assert_eq!(d, json!({today.to_string():{"睡眠":7}}));
        assert_eq!(u, json!({"睡眠":"h"}));
        assert_eq!(w, json!([]));
    }
}
