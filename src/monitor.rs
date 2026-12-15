use super::*;
use anyhow::{Context, Result, ensure};
use chrono::{Days, Local, NaiveDate};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};
static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Serialize, Deserialize)]
struct Spec {
    metric: String,
    op: String,
    days: u64,
}
#[derive(Serialize, Deserialize)]
struct Monitor {
    spec: Spec,
    code: String,
    version: usize,
    previous: Option<String>,
    current: Value,
    prior: Value,
    checked: String,
    failed: bool,
    #[serde(default)]
    last_repair: Option<NaiveDate>,
}
type Registry = BTreeMap<String, Monitor>;
fn read(root: &Path) -> Result<Registry> {
    let p = root.join("monitors.json");
    if !p.try_exists()? {
        return Ok(Registry::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}
fn reference(op: &str, values: &[Value]) -> Option<f64> {
    let mut nums: Vec<_> = values.iter().filter_map(Value::as_f64).collect();
    nums.sort_by(f64::total_cmp);
    let n = nums.len();
    if n == 0 {
        return None;
    }
    Some(match op {
        "sum" => nums.iter().sum(),
        "mean" => nums.iter().sum::<f64>() / n as f64,
        "median" => (nums[(n - 1) / 2] + nums[n / 2]) / 2.,
        "min" => nums[0],
        "max" => nums[n - 1],
        "trend" => {
            let pairs: Vec<_> = values
                .iter()
                .enumerate()
                .filter_map(|(i, v)| Some((i as f64, v.as_f64()?)))
                .collect();
            if n < 2 {
                return None;
            }
            let center = pairs.iter().map(|(x, _)| x).sum::<f64>() / n as f64;
            pairs.iter().map(|(x, y)| (x - center) * y).sum::<f64>()
                / pairs.iter().map(|(x, _)| (x - center).powi(2)).sum::<f64>()
        }
        _ => return None,
    })
}
fn window(data: &Value, spec: &Spec, end: NaiveDate) -> Vec<Value> {
    let mut values = vec![Value::Null; spec.days as usize];
    if matches!(spec.metric.as_str(), "跑量" | "跑步时长") {
        if let Some(items) = data["workouts"].as_array() {
            for w in items {
                if !w["sport"].as_str().is_some_and(|name| name.contains('跑')) {
                    continue;
                }
                let Some(date) = w["day"].as_str().and_then(|s| s.parse::<NaiveDate>().ok()) else {
                    continue;
                };
                let i = (end - date).num_days();
                if i < 0 || i >= spec.days as i64 {
                    continue;
                }
                if let Some(n) = w[if spec.metric == "跑量" {
                    "km"
                } else {
                    "minutes"
                }]
                .as_f64()
                {
                    let slot = &mut values[(spec.days - 1 - i as u64) as usize];
                    *slot = json!(slot.as_f64().unwrap_or(0.) + n);
                }
            }
        }
    } else {
        for (i, slot) in values.iter_mut().rev().enumerate() {
            let key = (end - Days::new(i as u64)).to_string();
            *slot = data["daily"][key][&spec.metric].clone();
        }
    }
    values
}
fn matches_expected(output: &Value, expected: Option<f64>) -> bool {
    match expected {
        Some(n) => output
            .as_f64()
            .is_some_and(|v| (n - v).abs() < 1e-6 * n.abs().max(1.)),
        None => output.is_null(),
    }
}
async fn validate(data: &Value, spec: &Spec, code: &str) -> Result<(Value, Value)> {
    ensure!(
        code.len() <= 3000 && !code.trim().is_empty(),
        "代码须为 1 至 3000 字节"
    );
    let end = Local::now().date_naive();
    let mut sets = vec![
        vec![],
        vec![json!(null)],
        vec![json!(0)],
        vec![json!(2), json!(null), json!(0), json!(5.5)],
        vec![json!(6), json!(4), json!(1)],
        vec![json!(7), json!(3), json!(2), json!(10)],
    ];
    for n in 0..4 {
        sets.push(window(data, spec, end - Days::new(n * spec.days)))
    }
    // Every fixture is run in a fresh process. Only numbers and null are passed.
    let mut outputs = vec![];
    for (i, values) in sets.iter().enumerate() {
        let expected = reference(&spec.op, values);
        let result = tokio::time::timeout(
            Duration::from_millis(750),
            eval::run(&json!({"values":values}), code),
        )
        .await
        .context("执行超时")??;
        if !matches_expected(&result, expected) {
            if i < 6 {
                anyhow::bail!(
                    "样例 {} 应返回 {}，请修正后重试",
                    json!(values),
                    json!(expected)
                )
            }
            anyhow::bail!("历史窗口复算不一致，请检查缺失值和精度")
        }
        outputs.push(json!({"value":expected.map(engine::round),"samples":values.iter().filter(|v|v.is_number()).count()}));
    }
    Ok((outputs[6].clone(), outputs[7].clone()))
}
fn publish(
    data: &Value,
    spec: &Spec,
    code: String,
    old: Option<&Monitor>,
    (current, prior): (Value, Value),
) -> Monitor {
    let unit = match spec.metric.as_str() {
        "跑量" => "km",
        "跑步时长" => "分钟",
        k => data["units"][k].as_str().unwrap_or(""),
    };
    let unit = match unit {
        "h" => "小时",
        "count" => "次",
        "count/min" => "次/分",
        other => other,
    };
    let mut current = current;
    current["unit"] = json!(if spec.op == "trend" {
        format!("{unit}/天")
    } else {
        unit.to_owned()
    });
    let changed = old.is_some_and(|m| m.code != code);
    Monitor {
        spec: spec.clone(),
        version: old.map_or(1, |m| m.version + usize::from(changed)),
        previous: old.and_then(|m| {
            if changed {
                Some(m.code.clone())
            } else {
                m.previous.clone()
            }
        }),
        code,
        current,
        prior,
        checked: Local::now().to_rfc3339(),
        failed: false,
        last_repair: old.and_then(|m| m.last_repair),
    }
}
pub async fn create(root: &Path, data: &Value, args: &Value, code: &str) -> Result<Value> {
    let spec: Spec = serde_json::from_value(args.clone()).context("需要 metric、days 和 op")?;
    ensure!(
        (1..=180).contains(&spec.days)
            && matches!(
                spec.op.as_str(),
                "mean" | "median" | "min" | "max" | "sum" | "trend"
            ),
        "无效窗口或操作"
    );
    ensure!(
        data["units"][&spec.metric].is_string()
            || matches!(spec.metric.as_str(), "跑量" | "跑步时长"),
        "请选择实际存在的中文指标名"
    );
    let key = format!("{}-{}-{}", spec.metric, spec.days, spec.op);
    let _guard = LOCK.lock().await;
    let mut tools = read(root)?;
    ensure!(
        tools.contains_key(&key) || tools.len() < 12,
        "最多监控 12 项"
    );
    let result = validate(data, &spec, code).await?;
    let tool = publish(data, &spec, code.into(), tools.get(&key), result);
    let response = json!({"validated":true,"version":tool.version,"current":tool.current,"previousWindow":tool.prior,"ending":Local::now().date_naive()});
    tools.insert(key, tool);
    engine::save(&root.join("monitors.json"), &tools)?;
    Ok(response)
}
pub async fn status(State(s): State<Shared>) -> Result<Json<Value>, Code> {
    let tools = read(&s.svc.root).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!(tools)))
}
#[derive(Deserialize)]
pub struct Change {
    key: String,
    version: usize,
    action: String,
}
pub async fn change(State(s): State<Shared>, Json(c): Json<Change>) -> Result<Json<Value>, Code> {
    let root = &s.svc.root;
    let _guard = LOCK.lock().await;
    let mut tools = read(root).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    let m = tools
        .get(&c.key)
        .filter(|m| m.version == c.version)
        .ok_or(Code::CONFLICT)?;
    match c.action.as_str() {
        "stop" => {
            tools.remove(&c.key);
        }
        "rollback" => {
            let code = m.previous.clone().ok_or(Code::BAD_REQUEST)?;
            let data = eval::snapshot(root, Local::now().date_naive())
                .await
                .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
            let result = validate(&data, &m.spec, &code)
                .await
                .map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
            let tool = publish(&data, &m.spec, code, Some(m), result);
            tools.insert(c.key, tool);
        }
        _ => return Err(Code::BAD_REQUEST),
    }
    engine::save(&root.join("monitors.json"), &tools).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!(tools)))
}
pub async fn refresh(root: PathBuf) {
    let _guard = LOCK.lock().await;
    let Ok(mut tools) = read(&root) else { return };
    let initial = !root.join("monitors.json").exists();
    if tools.is_empty() && !initial {
        return;
    }
    let Ok(data) = eval::snapshot(&root, Local::now().date_naive()).await else {
        return;
    };
    for t in tools.values_mut() {
        match validate(&data, &t.spec, &t.code).await {
            Ok(result) => *t = publish(&data, &t.spec, t.code.clone(), Some(t), result),
            Err(_) => {
                t.failed = true;
                if let Some(old) = t.previous.clone()
                    && let Ok(result) = validate(&data, &t.spec, &old).await
                {
                    *t = publish(&data, &t.spec, old, Some(t), result);
                }
            }
        }
    }
    // Set up two local baselines once. An explicitly empty registry stays empty.
    if initial {
        if !data["daily"].as_object().is_some_and(|r| !r.is_empty())
            && !data["workouts"].as_array().is_some_and(|r| !r.is_empty())
        {
            return;
        }
        for (name, op, expr) in [("睡眠", "mean", "sum / n.length"), ("跑量", "sum", "sum")] {
            let spec = Spec {
                metric: name.into(),
                op: op.into(),
                days: 7,
            };
            let code = format!(
                "const n = data.values.filter(Number.isFinite);\nif (!n.length) return null;\nconst sum = n.reduce((a, b) => a + b, 0);\nreturn {expr};"
            );
            if let Ok(result) = validate(&data, &spec, &code).await {
                tools.insert(
                    format!("{name}-7-{op}"),
                    publish(&data, &spec, code, None, result),
                );
            }
        }
    }
    let _ = engine::save(&root.join("monitors.json"), &tools);
}
pub fn names(root: &Path) -> Value {
    json!(
        read(root)
            .unwrap_or_default()
            .into_keys()
            .collect::<Vec<_>>()
    )
}
pub fn catalog(root: &Path) -> Value {
    let mut list = json!({});
    if let Ok(tools) = read(root) {
        for (k, t) in tools {
            list[k] = json!({"spec":t.spec,"version":t.version,"failed":t.failed,"code":t.code,"current":t.current,"prior":t.prior,"checked":t.checked})
        }
    }
    list
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_checks() {
        let a = vec![json!(3), json!(null), json!(0), json!(6)];
        assert_eq!(reference("mean", &a), Some(3.));
        assert_eq!(reference("median", &a), Some(3.));
        assert_eq!(
            reference("trend", &[json!(0), json!(null), json!(4)]),
            Some(2.)
        );
        assert!(!matches_expected(&json!(0), None));
    }
}

// Repairs get the mathematical contract and synthetic counterexamples only.
// A version may change while waiting on the model; recheck it before committing.
pub async fn repair(s: &Shared) -> Result<()> {
    let Some(key) = s.key.as_ref() else {
        return Ok(());
    };
    let root = &s.svc.root;
    let today = Local::now().date_naive();
    let (name, version, spec) = {
        let _guard = LOCK.lock().await;
        let mut tools = read(root)?;
        let Some((name, m)) = tools
            .iter_mut()
            .find(|(_, m)| m.failed && m.last_repair != Some(today))
        else {
            return Ok(());
        };
        m.last_repair = Some(today);
        let job = (name.clone(), m.version, m.spec.clone());
        engine::save(&root.join("monitors.json"), &tools)?;
        job
    };
    let data = eval::snapshot(root, today).await?;
    let mut feedback = String::new();
    for _ in 0..2 {
        let contract = match spec.op.as_str() {
            "sum" => "SUM all numeric samples, e.g. [3,null,5] => 8",
            "mean" => "arithmetic mean of numeric samples, e.g. [3,null,5] => 4",
            "median" => "median of numeric samples, averaging the central pair when even",
            "min" => "smallest numeric sample",
            "max" => "largest numeric sample",
            "trend" => "least squares slope vs original zero-based indices, null below 2 samples",
            _ => anyhow::bail!("op"),
        };
        let prompt = format!(
            "Use code_eval. Write only a JS function body with return. Input is data.values, an array of numbers and null. Skip nulls but keep zeros. No rounding. Return null with no numeric samples. {feedback} Required operation: {contract}."
        );
        let mut tool = eval::tool();
        tool["description"] =
            json!("Validate JS function body against numeric test cases. Only data.values exists.");
        tool["parameters"]["properties"]["code"]["description"] =
            json!("JS function body. Input data.values only.");
        tool["parameters"]["properties"]
            .as_object_mut()
            .unwrap()
            .remove("monitor");
        let res:Value=s.http.post("https://api.deepseek.com/responses").bearer_auth(key)
          .timeout(Duration::from_secs(25))
          .json(&json!({"model":"deepseek-flash","input":[{"role":"user","content":prompt}],"tools":[tool],"tool_choice":"required","reasoning":{"effort":"none"},"max_output_tokens":800})).send().await?.error_for_status()?.json().await?;
        let candidate = res["output"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|v| v["type"] == "function_call" && v["name"] == "code_eval")
            })
            .and_then(|v| v["arguments"].as_str())
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok());
        let Some(code) = candidate.as_ref().and_then(|args| args["code"].as_str()) else {
            continue;
        };
        match validate(&data, &spec, code).await {
            Ok(result) => {
                let _guard = LOCK.lock().await;
                let mut tools = read(root)?;
                let Some(m) = tools
                    .get_mut(&name)
                    .filter(|m| m.failed && m.version == version && m.last_repair == Some(today))
                else {
                    return Ok(());
                };
                *m = publish(&data, &spec, code.into(), Some(m), result);
                engine::save(&root.join("monitors.json"), &tools)?;
                return Ok(());
            }
            Err(e) => feedback = format!("Earlier candidate: {code}. Validation feedback: {e}"),
        }
    }
    anyhow::bail!("no valid candidate")
}
