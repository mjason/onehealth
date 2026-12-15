use super::*;

fn median(mut v: Vec<f64>, min: usize) -> Option<f64> {
    if v.len() < min {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some((v[v.len() / 2] + v[(v.len() - 1) / 2]) / 2.)
}

// Match the elapsed-time halves and paired-sample coverage used by the chart.
fn halves(points: &Value) -> Option<(i64, i64)> {
    let rows = points.as_array()?;
    let half = rows.last()?[0].as_f64()? / 2.;
    if half < 60. {
        return None;
    }
    let mut sums = [[0.; 3]; 2];
    for pair in rows.windows(2) {
        let p = &pair[0];
        let (Some(t), Some(end), Some(speed), Some(hr)) = (
            p[0].as_f64(),
            pair[1][0].as_f64(),
            p[4].as_f64(),
            p[5].as_f64(),
        ) else {
            continue;
        };
        if end <= t || end - t > 10. || speed < 0. || hr <= 0. {
            continue;
        }
        for (s, dt) in sums.iter_mut().zip([end.min(half) - t, end - t.max(half)]) {
            if dt > 0. {
                s[0] += dt;
                s[1] += dt * speed;
                s[2] += dt * hr;
            }
        }
    }
    if sums.iter().any(|s| s[0] < half * 0.75 || s[1] <= 0.) {
        return None;
    }
    let [a, b] = sums.map(|[t, m, h]| ((1000. * t / m).round() as i64, (h / t).round() as i64));
    Some((b.0 - a.0, b.1 - a.1))
}

fn recovery(days: &Days, date: NaiveDate) -> Option<&'static str> {
    // Only completed days before this workout, including when backfilling an older run.
    let delta = |name: &str| -> Option<f64> {
        let get = |i| {
            days.get(&(date - Duration::days(i)).to_string())?
                .get(name)
                .copied()
                .filter(|x| *x > 0.)
        };
        Some(
            median((1..=7).filter_map(get).collect(), 4)?
                - median((8..=35).filter_map(get).collect(), 14)?,
        )
    };
    let (sleep, rest, hrv) = (delta("睡眠"), delta("静息心率"), delta("HRV"));
    if sleep.is_some_and(|s| s <= -0.5) && rest.is_some_and(|r| r >= 2.) {
        Some("跑前一周睡眠减少且静息心率升高")
    } else if rest.is_some_and(|r| r >= 2.) && hrv.is_some_and(|h| h <= -3.) {
        Some("跑前一周静息心率升高且 HRV 下降")
    } else {
        None
    }
}
fn sentence(
    w: &Workout,
    all: &[Workout],
    days: &Days,
    split: Option<(i64, i64)>,
    extra: &Value,
) -> String {
    let date = day(w.start);
    let pace = |r: &Workout| {
        r.km.filter(|d| *d > 0. && r.minutes > 0.)
            .map(|d| 60. * r.minutes / d)
    };
    let history = pace(w).and_then(|now| {
        let hr = w.bpm.filter(|v| *v > 0.)?;
        let earlier = all
            .iter()
            .filter(|r| {
                r.start < w.start
                    && r.source == w.source
                    && r.sport == w.sport
                    && r.coros_kind == w.coros_kind
                    && r.start >= w.start - Duration::days(91)
                    && day(r.start) >= date - Duration::days(90)
                    && r.bpm.is_some_and(|b| b > 0. && (b - hr).abs() <= 5.)
                    && r.km.is_some_and(|d| (d / w.km.unwrap() - 1.).abs() <= 0.25)
            })
            .filter_map(pace)
            .collect();
        Some((now - median(earlier, 3)?).round() as i64)
    });
    let base = if let Some(diff) = history {
        if diff == 0 {
            "相近心率下配速与历史中位数持平".to_owned()
        } else {
            format!(
                "相近心率下每公里比以往{} {} 秒",
                if diff < 0 { "快" } else { "慢" },
                diff.abs()
            )
        }
    } else if let Some(sec) = pace(w) {
        let t = sec.round() as i64;
        format!(
            "这次跑了 {:.2} 公里，平均配速 {}′{:02}″",
            w.km.unwrap(),
            t / 60,
            t % 60
        )
    } else {
        format!("这次跑了 {:.1} 分钟", w.minutes)
    };
    let mut clauses = vec![base];
    let mut tip = None;
    if let Some((p, h)) = split {
        if p > 0 && h > 0 {
            clauses.push(format!("后半程每公里慢了 {p} 秒，心率却高了 {h} bpm"));
            tip = Some("若想匀速跑，下次可放慢起步");
        } else if p < 0 {
            clauses.push(format!(
                "后半程比前半程每公里快 {} 秒，心率{}",
                -p,
                if h > 0 {
                    format!("高了 {h} bpm")
                } else if h < 0 {
                    format!("低了 {} bpm", -h)
                } else {
                    "持平".into()
                }
            ));
        } else if p > 0 {
            clauses.push(format!("后半程每公里慢了 {p} 秒"))
        } else {
            clauses.push("前后半程配速持平".into())
        }
    } else if let Some(times) = extra["laps"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let metres = r["distance"].as_f64()? / 100.;
                    let seconds = r["time"].as_f64()?;
                    ((metres - 1000.).abs() <= 5. && seconds > 0.)
                        .then_some((seconds * 1000. / metres).round() as i64)
                })
                .collect::<Vec<_>>()
        })
        .filter(|v| v.len() >= 2)
    {
        let diff = times.last().unwrap() - times[0];
        clauses.push(if diff == 0 {
            "首尾两个完整公里配速一致".to_owned()
        } else {
            format!(
                "最后一个完整公里比首公里{} {} 秒",
                if diff > 0 { "慢" } else { "快" },
                diff.abs()
            )
        });
    } else if let Some(hr) = w.bpm.filter(|h| *h > 0.) {
        clauses.push(format!("平均心率 {hr:.0} bpm"));
    }
    let focus = extra["details"]["focus"].as_str().unwrap_or("");
    if let Some(context) = recovery(days, date) {
        if clauses.len() > 1 && split.is_some() {
            clauses.remove(0);
        }
        clauses.push(context.to_owned());
        tip = Some("若仍疲惫，先安排休息");
    } else if w.coros_kind == Some(102)
        || extra["details"]["ascent"]
            .as_f64()
            .is_some_and(|m| m >= 100.)
    {
        tip = Some("结合爬升看配速，优先比较同一路段");
    } else if matches!(focus, "Speed" | "Anaerobic" | "Threshold") {
        tip = Some("复盘时分开看快段和恢复段");
    } else if tip.is_none() && history.is_none() && split.is_none() {
        tip = Some("下次选相似路线，积累可比记录");
    }
    if let Some(t) = tip {
        clauses.push(t.into())
    }
    clauses.join("，") + "。"
}

pub(super) fn build(
    dir: &Path,
    db: &Value,
    all: &[Workout],
    days: &Days,
    training: &Value,
) -> Value {
    let mut out = json!({});
    let mut splits = Map::new();
    if dir.join("tracks").is_dir()
        && let Some(activities) = db["activities"].as_object()
    {
        for (k, v) in activities {
            let Some(id) = k
                .strip_prefix("coros-")
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            else {
                continue;
            };
            let Some(start) = v["start"].as_f64() else {
                continue;
            };
            let summary = dir.join(format!("splits/{id}.json"));
            let delta = if let Ok(bytes) = fs::read(&summary) {
                serde_json::from_slice(&bytes).ok()
            } else if let Ok(track) = get(&dir.join(format!("tracks/{id}.json"))) {
                let value = halves(&track["points"]);
                if value.is_some() {
                    let _ = save(&summary, &value);
                }
                value
            } else {
                None
            };
            if let Some(delta) = delta {
                splits.insert((start * 1000.) as i64, delta);
            }
        }
    }
    for w in all.iter().filter(|w| w.sport.contains('跑')) {
        let key = w.start.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        let split = w
            .coros_kind
            .and_then(|_| splits.get(&w.start.timestamp_millis()).copied());
        out[&key] = json!(sentence(w, all, days, split, &training[&key]));
    }
    out
}
pub(crate) fn update(root: &Path, start: DateTime<Utc>, track: &Value) -> Result<bool> {
    let Some(delta) = halves(&track["points"]) else {
        return Ok(false);
    };
    let path = root.join("summary/overview.json");
    let mut overview = get(&path)?;
    let all: Vec<Workout> = serde_json::from_value(overview["workouts"].clone())?;
    let Some(w) = all
        .iter()
        .find(|w| w.start == start && w.sport.contains('跑'))
    else {
        return Ok(false);
    };
    let key = start.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
    let days: Days = serde_json::from_value(overview["daily"].clone())?;
    let training = get(&root.join("summary/training.json"))?;
    overview["recaps"][&key] = json!(sentence(w, &all, &days, Some(delta), &training[&key]));
    save(&path, &overview)?;
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_coverage() {
        let points = json!(
            (0..=120)
                .map(|t| if t < 60 {
                    json!([t, null, null, null, 4, 140])
                } else {
                    json!([t, null, null, null, 2, 150])
                })
                .collect::<Vec<_>>()
        );
        assert_eq!(halves(&points), Some((250, 10)));
        assert!(
            halves(&json!([
                [0, null, null, null, 2, 120],
                [120, null, null, null, 2, 120]
            ]))
            .is_none()
        );
    }
    #[test]
    fn no_future_records() {
        let w:Workout=serde_json::from_value(json!({"sport":"跑步","minutes":25,"km":5,"bpm":140,"source":"高驰 MCP","start":"2025-04-03T10:00:00Z"})).unwrap();
        let mut earlier = w.clone();
        earlier.minutes = 26.;
        earlier.start -= Duration::days(7);
        let mut future = w.clone();
        future.start += Duration::days(1);
        let text = sentence(
            &w,
            &[earlier.clone(), earlier.clone(), future],
            &Days::new(),
            None,
            &Value::Null,
        );
        assert!(!text.contains("以往"));
        let text = sentence(
            &w,
            &vec![earlier; 3],
            &Days::new(),
            Some((20, 5)),
            &Value::Null,
        );
        assert!(text.contains("快 12 秒") && text.contains("慢了 20 秒"));
        assert_eq!(text.matches('。').count(), 1);
    }
}
