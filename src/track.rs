use crate::{Code, Shared, engine, gateway::Gateway};
use anyhow::{Result, ensure};
use axum::{Json, extract::State};
use chrono::{DateTime, Utc};
use fitparser::profile::MesgNum;
use serde_json::{Value, json};

fn activity(db: &Value, start: DateTime<Utc>) -> Option<(&str, u64)> {
    db["ids"].as_object()?.iter().find_map(|(id, t)| {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let ts = db["activities"][format!("coros-{id}")]["start"].as_f64()?;
        ((ts * 1000.) as i64 == start.timestamp_millis()).then_some((id.as_str(), t.as_u64()?))
    })
}

// Project into metres relative to the first fix. No absolute positions enter the web response or cache.
fn offset(origin: &mut Option<(f64, f64)>, lat: f64, lon: f64) -> Option<(f64, f64)> {
    let scale = std::f64::consts::PI / 2147483648.;
    let (a, b) = (lat * scale, lon * scale);
    if a.abs() > std::f64::consts::FRAC_PI_2
        || b.abs() > std::f64::consts::PI
        || (a == 0. && b == 0.)
    {
        return None;
    }
    let (y, x) = *origin.get_or_insert((a, b));
    let delta = (b - x).sin().atan2((b - x).cos());
    Some((
        engine::round(delta * y.cos() * 6371000.),
        engine::round((a - y) * 6371000.),
    ))
}
fn parse(data: &[u8], kind: u64) -> Result<Value> {
    ensure!(data.get(8..12) == Some(b".FIT".as_slice()));
    let records = fitparser::from_bytes(data)?;
    let mut points = Vec::new();
    let mut origin = None;
    let mut first = None;
    let mut laps = Vec::new();
    let mut previous = -1.;
    let run = matches!(kind, 100..=102);
    for r in records {
        if !matches!(r.kind(), MesgNum::Record | MesgNum::Lap) {
            continue;
        }
        let field = |name: &str| -> Option<f64> {
            let value: f64 = r
                .fields()
                .iter()
                .find(|f| f.name() == name)?
                .value()
                .clone()
                .try_into()
                .ok()?;
            value.is_finite().then_some(value)
        };
        let cadence = |n: f64| if run { n * 2. } else { n };
        if r.kind() == MesgNum::Lap {
            if let (Some(m), Some(sec)) = (field("total_distance"), field("total_timer_time"))
                && m > 0.
                && sec > 0.
            {
                laps.push(json!({"distance":m*100.,"time":sec,"avgHr":field("avg_heart_rate"),"avgPower":field("avg_power"),"avgCadence":field("avg_cadence").map(cadence)}));
            }
            continue;
        }
        let Some(ts) = field("timestamp") else {
            continue;
        };
        let t = ts - *first.get_or_insert(ts);
        if t <= previous {
            continue;
        }
        previous = t;
        let fix = field("position_lat")
            .zip(field("position_long"))
            .and_then(|(a, b)| offset(&mut origin, a, b));
        let speed = field("enhanced_speed").or_else(|| field("speed"));
        let alt = field("enhanced_altitude").or_else(|| field("altitude"));
        let hr = field("heart_rate").filter(|v| *v > 0.);
        let steps = field("cadence").map(cadence);
        // Seconds, east/north metres, distance, m/s, bpm, cadence, W, elevation, contact ms, stride mm, vertical mm.
        points.push(json!([
            t as i64,
            fix.map(|p| p.0),
            fix.map(|p| p.1),
            field("distance"),
            speed,
            hr,
            steps,
            field("power"),
            alt,
            field("stance_time"),
            field("step_length"),
            field("vertical_oscillation")
        ]));
    }
    ensure!(!points.is_empty());
    Ok(json!({"points":points,"laps":laps}))
}
pub async fn track(State(s): State<Shared>, Json(body): Json<Value>) -> Result<Json<Value>, Code> {
    let start: DateTime<Utc> = body["start"]
        .as_str()
        .and_then(|v| v.parse().ok())
        .ok_or(Code::BAD_REQUEST)?;
    fetch(&s.svc, start).await.map(Json)
}
pub fn cached(root: &std::path::Path, start: DateTime<Utc>) -> Result<Value> {
    let dir = root.join("coros");
    let db = engine::get(&dir.join("coros.json"))?;
    let (id, _) = activity(&db, start).ok_or(anyhow::anyhow!("activity"))?;
    engine::get(&dir.join(format!("tracks/{id}.json")))
}
pub const COLUMNS: [&str; 12] = [
    "seconds",
    "eastM",
    "northM",
    "distanceM",
    "speedMs",
    "bpm",
    "cadence",
    "watts",
    "elevationM",
    "contactMs",
    "strideMm",
    "verticalMm",
];
pub async fn fetch(svc: &crate::service::Service, start: DateTime<Utc>) -> Result<Value, Code> {
    let dir = svc.root.join("coros");
    let db: Value = serde_json::from_slice(
        &tokio::fs::read(dir.join("coros.json"))
            .await
            .map_err(|_| Code::NOT_FOUND)?,
    )
    .map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
    let (id, kind) = activity(&db, start).ok_or(Code::NOT_FOUND)?;
    let cache = dir.join(format!("tracks/{id}.json"));
    if let Ok(bytes) = tokio::fs::read(&cache).await
        && let Ok(v) = serde_json::from_slice(&bytes)
    {
        return Ok(v);
    }
    let lock = svc.coros_lock.try_lock().map_err(|_| Code::CONFLICT)?;
    let gateway = Gateway::new().await.map_err(|_| Code::BAD_GATEWAY)?;
    let mut exercises = Value::Null;
    if kind == 402 && !dir.join(format!("laps/{id}.json")).exists() {
        let state = engine::get(&dir.join("progress.json")).unwrap_or_default();
        let key = format!("laps/{id}");
        if state["paused"][&key].is_null()
            && state["retry"][&key].is_null()
            && let Ok(text) = gateway
                .call(
                    "queryActivityLapData",
                    &json!({"labelId":id,"sportType":kind}),
                )
                .await
            && let Ok(raw) = serde_json::from_str(&text)
        {
            exercises = engine::strength(&raw);
        }
    }
    let bytes = gateway
        .fit(&json!({"labelId":id,"sportType":kind}))
        .await
        .map_err(|_| Code::BAD_GATEWAY)?;

    let v = tokio::task::spawn_blocking(move || {
        let mut v = parse(&bytes, kind).map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
        if exercises.is_array() {
            v["exercises"] = exercises;
        }
        engine::save(&cache, &v).map_err(|_| Code::INSUFFICIENT_STORAGE)?;
        Ok::<_, Code>(v)
    })
    .await
    .map_err(|_| Code::UNPROCESSABLE_ENTITY)??;
    drop(lock);
    let mut v = v;
    if matches!(kind, 100..=102) {
        let _writer = svc.writer.lock().await;
        let root = svc.root.clone();
        v = tokio::task::spawn_blocking(move || {
            let mut v = v;
            if engine::recap::update(&root, start, &v).unwrap_or(false) {
                v["recapUpdated"] = json!(true)
            }
            v
        })
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_projection() {
        let mut origin = None;
        assert_eq!(offset(&mut origin, 0., 0.), None);
        assert_eq!(offset(&mut origin, 100000., 300000.), Some((0., 0.)));
        let (x, y) = offset(&mut origin, 101000., 302000.).unwrap();
        assert!((x - 18.64).abs() < 0.1 && (y - 9.32).abs() < 0.1);
        assert!(parse(b"invalid", 100).is_err());
    }
    #[test]
    fn lookup_requires_matching_activity() {
        let db = json!({"ids":{"12":101},"activities":{"coros-12":{"start":1234.123}}});
        assert_eq!(
            activity(&db, DateTime::from_timestamp_millis(1234123).unwrap()),
            Some(("12", 101))
        );
        assert_eq!(
            activity(&db, DateTime::from_timestamp_millis(1234000).unwrap()),
            None
        );
    }
}
