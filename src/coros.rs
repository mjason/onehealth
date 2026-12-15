use crate::{
    engine::{get, round, save},
    gateway::Gateway,
};
use anyhow::{Context, Result, ensure};
use chrono::{Duration, Local, NaiveDate, TimeZone, Utc};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn sport(name: &str) -> &'static str {
    let name = name.to_lowercase();
    for (words, label) in [
        ("trail run|越野", "越野跑"),
        ("run|跑步", "跑步"),
        ("cycl|bik|骑行", "骑行"),
        ("swim|游泳", "游泳"),
        ("walk|步行", "步行"),
        ("hik|徒步", "徒步"),
        ("strength|力量", "力量"),
        ("yoga", "瑜伽"),
        ("rower|rowing", "划船"),
    ] {
        if words.split('|').any(|w| name.contains(w)) {
            return label;
        }
    }
    "其他"
}
fn activities(text: &str, db: &mut Value) -> Result<usize> {
    let head = Regex::new(
        r"(?m)^\s*\d+\.\s+(.+?)\s+[—–-]\s*(20\d\d-\d\d-\d\d)(?:[ T](\d\d:\d\d(?::\d\d)?))?",
    )?;
    let duration = Regex::new(r"(?i)(?:Duration|时长)[:：]\s*(?:(\d+):)?(\d+):(\d+)")?;
    let label = Regex::new(r"(?i)LabelId:\s*(\d+)")?;
    let kind = Regex::new(r"(?i)SportType:\s*(\d+)")?;
    let stamp = Regex::new(r"startTimestamp=(\d+)")?;
    let dist = Regex::new(r"(?i)(?:Distance|距离)[:：]\s*([\d.,]+)\s*(km|公里|m|米)")?;
    let pulse = Regex::new(r"(?i)(?:Avg HR|平均心率)[:：]\s*(\d+)")?;
    let kcal = Regex::new(r"(?i)(?:Calories|热量)[:：]\s*([\d,.]+)")?;
    let blocks = head.captures_iter(text).collect::<Vec<_>>();
    let count = blocks.len();
    ensure!(
        count > 0 || text.to_lowercase().contains("no sport records") || text.contains("0 records")
    );
    if let Some(c) = Regex::new(r"(?i)\((\d+) records?\)")?.captures(text) {
        ensure!(c[1].parse::<usize>()? == count)
    }
    for (i, h) in blocks.iter().enumerate() {
        let block = &text[h.get(0).unwrap().start()
            ..blocks
                .get(i + 1)
                .map(|n| n.get(0).unwrap().start())
                .unwrap_or(text.len())];
        let d = duration.captures(block).context("duration")?;
        let minutes = round(
            d.get(1).map_or("0", |m| m.as_str()).parse::<f64>()? * 60.
                + d[2].parse::<f64>()?
                + d[3].parse::<f64>()? / 60.,
        );
        let ts = stamp.captures(block);
        let name = sport(&h[1]);
        let start = if let Some(ref t) = ts {
            let n = t[1].parse::<f64>()?;
            if n > 1e12 { n / 1000. } else { n }
        } else {
            let time = h.get(3).map_or("12:00:00", |m| m.as_str());
            let time = if time.len() == 5 {
                format!("{time}:00")
            } else {
                time.to_owned()
            };
            Local
                .from_local_datetime(&h[2].parse::<NaiveDate>()?.and_time(time.parse()?))
                .earliest()
                .context("date")?
                .timestamp() as f64
        };
        let mut item = json!({"sport":name,"source":"高驰 MCP","minutes":minutes,"start":start,"dateOnly":ts.is_none()&&h.get(3).is_none()});
        if let Some(m) = dist.captures(block) {
            item["km"] = json!(
                m[1].replace(',', "").parse::<f64>()?
                    / if matches!(m[2].to_lowercase().as_str(), "m" | "米") {
                        1000.
                    } else {
                        1.
                    }
            )
        }
        for (k, re) in [("bpm", &pulse), ("kcal", &kcal)] {
            if let Some(m) = re.captures(block) {
                let n = m[1].replace(',', "").parse::<f64>()?;
                if k == "kcal" || n > 0. {
                    item[k] = json!(n)
                }
            }
        }
        let key = if let Some(m) = label.captures(block) {
            if let Some(t) = kind.captures(block) {
                db["ids"][&m[1]] = json!(t[1].parse::<u64>()?)
            }
            format!("coros-{}", &m[1])
        } else {
            format!(
                "{start}/{name}/{minutes}/{}",
                item["km"]
                    .as_f64()
                    .map(|x| x.to_string())
                    .unwrap_or_default()
            )
        };
        db["activities"][key] = item;
    }
    Ok(count)
}
fn loads(text: &str, db: &mut Value) -> Result<()> {
    let re = Regex::new(r"^(?:---\s*)?(20\d\d)[-/]?(\d\d)[-/]?(\d\d)")?;
    let mut key = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(m) = re.captures(line) {
            key = format!("{}-{}-{}", &m[1], &m[2], &m[3])
        }
        if key.is_empty() {
            continue;
        }
        for (prefix, k) in [
            ("Short-Term Load:", "短期负荷"),
            ("Long-Term Load:", "长期负荷"),
            ("Load Ratio:", "负荷比"),
        ] {
            if let Some(n) = line
                .strip_prefix(prefix)
                .and_then(|v| v.split_whitespace().next())
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|n| n.is_finite() && *n >= 0.)
            {
                db["daily"][&key][k] = json!(n)
            }
        }
    }
    Ok(())
}
async fn sync(dir: &Path, g: &Gateway, full: bool) -> Result<bool> {
    let file = dir.join("coros.json");
    let mut db = if file.exists() {
        get(&file)?
    } else {
        json!({"daily":{},"activities":{},"ids":{}})
    };
    let today = Local::now().date_naive();
    let gap = db["checkedThrough"]
        .as_str()
        .and_then(|s| s.parse::<NaiveDate>().ok())
        .map_or(3650, |d| (today - d).num_days());
    let full = full || db["backfilled"] != true || gap > 30;
    let recent = if full { 365 } else { (gap + 3).max(7) };
    let first = today - Duration::days(recent - 1);
    let mut windows = vec![];
    if full {
        windows.push(("2010-01-01".parse()?, first - Duration::days(1)))
    }
    windows.push((first, today));
    while let Some((a, b)) = windows.pop() {
        let args = json!({"startDate":a.format("%Y%m%d").to_string(),"endDate":b.format("%Y%m%d").to_string(),"limit":100});
        let text = g.call("querySportRecords", &args).await?;
        let count = activities(&text, &mut db)?;
        let clean = text
            .lines()
            .filter(|l| {
                !l.trim().starts_with("Start Coordinates:") && !l.trim().starts_with("Location:")
            })
            .collect::<Vec<_>>()
            .join("\n");
        save(
            &dir.join(format!(
                "history/querySportRecords/{}-{}.json",
                a.format("%Y%m%d"),
                b.format("%Y%m%d")
            )),
            &json!({"tool":"querySportRecords","args":args,"text":clean}),
        )?;
        if count >= 100 {
            ensure!(a < b);
            let mid = a + Duration::days((b - a).num_days() / 2);
            windows.push((mid + Duration::days(1), b));
            windows.push((a, mid))
        }
    }
    let args = json!({"days":recent.min(31)});
    let failed = match g.call("queryTrainingLoadAssessment", &args).await {
        Ok(text) => {
            loads(&text, &mut db)?;
            save(
                &dir.join(format!(
                    "history/queryTrainingLoadAssessment/{today}-{}.json",
                    recent.min(31)
                )),
                &json!({"tool":"queryTrainingLoadAssessment","args":args,"text":text}),
            )?;
            false
        }
        Err(_) => true,
    };
    if !failed {
        db["checkedThrough"] = json!(today);
        db["backfilled"] = json!(true);
        if full {
            db["historyCheckedAt"] = json!(today)
        }
    }
    db["updatedAt"] = json!(Utc::now());
    db["failed"] = if failed {
        json!(["训练负荷"])
    } else {
        json!([])
    };
    save(&file, &db)?;
    Ok(failed)
}
pub async fn run(dir: &Path, mode: &str, id: Option<String>) -> Result<bool> {
    if matches!(mode, "sync" | "history") {
        return sync(dir, &Gateway::new().await?, mode == "history").await;
    }
    let db = get(&dir.join("coros.json"))?;
    let file = dir.join("progress.json");
    let state = if file.exists() {
        get(&file)?
    } else {
        json!({})
    };
    let change = matches!(mode, "pause" | "restore");
    let pause = mode == "pause";
    let group = if change {
        let id = id.context("id")?;
        Some(
            state[if pause { "pending" } else { "archived" }]
                .as_array()
                .context("queue")?
                .iter()
                .find(|x| x["id"] == id)
                .context("stale")?
                .clone(),
        )
    } else {
        None
    };
    let mut ids = db["ids"]
        .as_object()
        .context("ids")?
        .iter()
        .filter(|(k, _)| !k.is_empty() && k.bytes().all(|n| n.is_ascii_digit()))
        .collect::<Vec<_>>();
    let activity = |id: &str| &db["activities"][format!("coros-{id}")];
    ids.sort_by_key(|(k, _)| std::cmp::Reverse(activity(k)["start"].as_f64().unwrap_or(0.) as i64));
    let total = ids.len() * 2;
    let mut done = 0;
    let mut budget = if change { 0 } else { 6 };
    let mut errors = 0;
    let now = Utc::now().timestamp_millis();
    let mut issues = BTreeMap::new();
    let mut next = json!({"paused":{},"retry":{},"reasons":{},"pending":[],"archived":[]});
    let mut gateway = None;
    for (label, kind) in ids {
        let a = activity(label);
        for (part, tool) in [
            ("details", "getActivityDetail"),
            ("laps", "queryActivityLapData"),
        ] {
            let key = format!("{part}/{label}");
            let path = dir.join(format!("{key}.json"));
            if path.exists() {
                done += 1;
                continue;
            }
            let mut paused = state["paused"][&key].as_i64();
            let mut retry = state["retry"][&key].as_i64();
            let mut reason = state["reasons"][&key].as_str().unwrap_or("unknown");
            let name = format!("activity-{label}-{reason}");
            if group.as_ref().is_some_and(|v| {
                v["id"] == name
                    && v["items"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|i| i == part))
            }) {
                paused = pause.then_some(now);
                retry = (!pause).then_some(now)
            }
            if paused.is_none()
                && budget > 0
                && errors < 2
                && (if mode == "retry" {
                    retry.is_some()
                } else {
                    retry.unwrap_or(0) <= now
                })
            {
                budget -= 1;
                if gateway.is_none() {
                    gateway = Some(Gateway::new().await?)
                }
                let args = json!({"labelId":label,"sportType":kind});
                match gateway.as_ref().unwrap().call(tool, &args).await {
                    Ok(text) => {
                        save(&path, &json!({"tool":tool,"args":args,"text":text}))?;
                        done += 1;
                        continue;
                    }
                    Err(e) => {
                        reason = match e.to_string().as_str() {
                            "generating" => "generating",
                            "range" => "range",
                            _ => "gateway",
                        };
                        retry = Some(now + 21600000);
                        errors += 1
                    }
                }
            }
            if paused.is_none() && retry.is_none() {
                continue;
            }
            if let Some(t) = paused {
                next["paused"][&key] = json!(t)
            } else {
                next["retry"][&key] = json!(retry)
            }
            next["reasons"][&key] = json!(reason);
            let bucket = if paused.is_some() {
                "archived"
            } else {
                "pending"
            };
            let name = format!("activity-{label}-{reason}");
            let issue=issues.entry((bucket,name.clone())).or_insert_with(||json!({"id":name,"reason":reason,"items":[],"sport":a["sport"],"start":a["start"],"archivedAt":paused,"retryAt":retry.unwrap_or(0)}));
            issue["items"].as_array_mut().unwrap().push(json!(part));
        }
    }
    for ((bucket, _), v) in issues {
        next[bucket].as_array_mut().unwrap().push(v)
    }
    next["done"] = json!(done);
    next["total"] = json!(total);
    next["errors"] = json!(next["retry"].as_object().unwrap().len());
    next["updated"] = json!(Utc::now());
    save(&file, &next)?;
    Ok(errors > 0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records() {
        let mut db = json!({"activities":{},"ids":{}});
        let text = "Sport Records (1 record)\n1. Outdoor Run — 2026-12-15\nTime Window: startTimestamp=1797292800\nDuration: 42:05 | Distance: 6.32 km\nAvg HR: 121 bpm | Calories: 233 kcal\nLabelId: 1 | SportType: 100";
        for _ in 0..2 {
            assert_eq!(activities(text, &mut db).unwrap(), 1)
        }
        assert_eq!(db["activities"].as_object().unwrap().len(), 1);
        assert_eq!(db["activities"]["coros-1"]["minutes"], 42.08);
        assert_eq!(db["ids"]["1"], 100);
    }
}
