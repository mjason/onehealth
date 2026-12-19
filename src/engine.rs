use anyhow::{Result, ensure};
use chrono::{DateTime, Duration, Local, NaiveDate, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap as Map, fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};
#[path = "apple.rs"]
mod apple;
#[path = "bridge.rs"]
pub(crate) mod bridge;
#[path = "insights.rs"]
mod insights;
#[path = "recap.rs"]
pub(crate) mod recap;
type Row = Map<String, f64>;
type Days = Map<String, Row>;
pub fn round(x: f64) -> f64 {
    (x * 100.).round() / 100.
}
pub fn get(p: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
pub fn save(p: &Path, v: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(v)?;
    if fs::read(p).is_ok_and(|b| b == bytes) {
        return Ok(());
    }
    write(p, &bytes)
}
pub fn write(p: &Path, b: &[u8]) -> Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension(crate::service::random());
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(b)?;
    f.sync_all()?;
    fs::rename(tmp, p)?;
    Ok(())
}
fn load<T: serde::de::DeserializeOwned + Default>(p: &Path) -> Result<T> {
    if !p.try_exists()? {
        return Ok(T::default());
    }
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Workout {
    start: DateTime<Utc>,
    sport: String,
    source: String,
    minutes: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    km: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kcal: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coros_kind: Option<u64>,
}
fn day(t: DateTime<Utc>) -> NaiveDate {
    t.with_timezone(&Local).date_naive()
}
fn wake(t: DateTime<Utc>) -> NaiveDate {
    day(t) + Duration::days((t.with_timezone(&Local).hour() >= 12) as i64)
}
fn noon(d: NaiveDate) -> DateTime<Utc> {
    Local
        .from_local_datetime(&d.and_hms_opt(12, 0, 0).unwrap())
        .earliest()
        .unwrap()
        .to_utc()
}
fn merge(mut all: Vec<Workout>) -> Vec<Workout> {
    all.sort_by_key(|w| (w.date_only.unwrap_or(false), w.start));
    let mut out: Vec<Workout> = vec![];
    for w in all {
        let only = w.date_only == Some(true);
        if let Some(a) = out.iter_mut().rev().find(|a| {
            let diff = (a.minutes - w.minutes).abs();
            (a.source == w.source
                && a.start == w.start
                && a.sport == w.sport
                && (!only || diff == 0.))
                || (a.source != w.source
                    && (a.sport == w.sport || a.sport == "其他" || w.sport == "其他")
                    && ((a.start - w.start).num_milliseconds().abs() <= 90000
                        || only && diff < 0.5 && day(a.start) == day(w.start))
                    && diff <= 1f64.max(a.minutes * 0.08))
        }) {
            if w.coros_kind.is_some() && a.coros_kind.is_none() {
                let mut primary = w;
                primary.km = primary.km.or(a.km);
                primary.bpm = primary.bpm.or(a.bpm);
                primary.kcal = primary.kcal.or(a.kcal);
                if primary.sport == "其他" {
                    primary.sport = a.sport.clone();
                }
                *a = primary;
                continue;
            }
            if a.sport == "其他" {
                a.sport = w.sport
            }
            a.km = a.km.or(w.km);
            a.bpm = a.bpm.or(w.bpm);
            a.kcal = a.kcal.or(w.kcal);
        } else {
            out.push(w)
        }
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.start));
    out
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Ord, PartialOrd)]
struct Segment {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    stage: String,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct History {
    daily: Days,
    workouts: Vec<Workout>,
    watch_only: bool,
    profile: Option<Value>,
    exported_at: Option<DateTime<Utc>>,
    hrv_series: Row,
    #[serde(skip)]
    pulse: Map<NaiveDate, Map<i64, f64>>,
    sleep_segments: Vec<Segment>,
    skipped: u64,
    count: u64,
}
impl History {
    fn include(&mut self, mut n: Self) {
        if n.watch_only && !self.watch_only {
            self.daily.clear();
            self.sleep_segments.clear();
            self.hrv_series.clear();
            self.watch_only = true;
            self.count = 0;
            self.skipped = 0
        }
        self.profile = n.profile.or(self.profile.take());
        self.exported_at = self.exported_at.max(n.exported_at);
        for (k, v) in n.daily {
            self.daily.entry(k).or_default().extend(v)
        }
        self.hrv_series.extend(n.hrv_series);
        self.sleep_segments.append(&mut n.sleep_segments);
        self.sleep_segments.sort();
        self.sleep_segments.dedup();
        self.workouts.append(&mut n.workouts);
        self.workouts = merge(std::mem::take(&mut self.workouts));
        self.count += n.count;
        self.skipped += n.skipped
    }
}
pub(crate) fn strength(payload: &Value) -> Value {
    let Some(rows) = payload["lapGroups"].as_array().and_then(|groups| {
        groups
            .iter()
            .filter_map(|g| g["laps"].as_array())
            .find(|laps| laps.iter().any(|l| l["exerciseNameKey"].is_string()))
    }) else {
        return json!([]);
    };
    json!(rows.iter().filter(|l|l["exerciseNameKey"].is_string()).map(|l|json!({
      "exercise":l["exerciseNameKey"],"sets":l["sets"],"reps":l["reps"],"seconds":l["time"],"bpm":l["avgHr"],"max":l["maxHr"]
    })).collect::<Vec<_>>())
}
fn extra(dir: &Path, id: &str, w: &Workout) -> Value {
    let mut result = json!({"laps":[]});
    if let Ok(raw) = get(&dir.join(format!("details/{id}.json"))) {
        let mut details = json!({});
        for line in raw["text"].as_str().unwrap_or("").lines() {
            let Some((k, v)) = line.split_once(':') else {
                continue;
            };
            let Some(token) = v.split_whitespace().next() else {
                continue;
            };
            let key = match k {
                "Training Load" => "load",
                "Aerobic TE" => "aerobic",
                "Anaerobic TE" => "anaerobic",
                "Elevation Gain / Loss" => {
                    if let Some(down) = v
                        .split_once('/')
                        .and_then(|(_, x)| x.split_whitespace().next())
                        .and_then(|x| x.parse::<f64>().ok())
                        .filter(|n| n.is_finite())
                    {
                        details["descent"] = json!(down.abs());
                    }
                    "ascent"
                }
                "Vertical Ratio" => "ratio",
                "Training Focus" => {
                    details["focus"] = json!(v.trim());
                    continue;
                }
                "Average Cadence" => "cadence",
                "Average Power" => "power",
                "Average Stride Length" => "stride",
                "Average Ground Time" => "contact",
                "Vertical Oscillation" => "oscillation",
                "Best Kilometer" if token.contains(':') => {
                    details["bestKm"] = json!(token);
                    continue;
                }
                _ => continue,
            };
            if let Ok(n) = token.trim_end_matches('%').parse::<f64>()
                && n >= 0.
                && n.is_finite()
            {
                details[key] = json!(n)
            }
        }
        result["details"] = details
    }
    if let Ok(raw) = get(&dir.join(format!("laps/{id}.json")))
        && let Ok(payload) = serde_json::from_str::<Value>(raw["text"].as_str().unwrap_or(""))
        && let Some(groups) = payload["lapGroups"].as_array()
    {
        if w.coros_kind == Some(402) {
            result["exercises"] = strength(&payload);
            return result;
        }
        let mut candidates: Vec<_> = groups.iter().collect();
        candidates.sort_by_key(|g| match g["type"].as_i64() {
            Some(10) => 0,
            Some(2) => 1,
            _ => 2,
        });
        for group in candidates {
            let Some(laps) = group["laps"].as_array() else {
                continue;
            };
            if laps.is_empty()
                || laps.iter().any(|l| {
                    ["distance", "time"]
                        .iter()
                        .any(|k| l[*k].as_f64().unwrap_or(0.) <= 0.)
                })
            {
                continue;
            }
            let km = laps
                .iter()
                .map(|l| l["distance"].as_f64().unwrap())
                .sum::<f64>()
                / 100000.;
            if w.km
                .is_some_and(|n| n > 0. && (n - km).abs() > 0.05f64.max(n * 0.02))
            {
                continue;
            }
            result["laps"] = json!(
                laps.iter()
                    .map(|l| {
                        let mut obj = json!({});
                        for k in [
                            "distance",
                            "time",
                            "avgHr",
                            "avgCadence",
                            "avgPower",
                            "maxHr",
                            "groundTime",
                            "elevGain",
                            "totalDescent",
                        ] {
                            if l[k].is_number() {
                                obj[k] = l[k].clone()
                            }
                        }
                        obj
                    })
                    .collect::<Vec<_>>()
            );
            break;
        }
    }
    result
}
fn index_pulse(root: &Path, samples: &Map<NaiveDate, Map<i64, f64>>) -> Result<()> {
    let dir = root.join("heart-rate");
    for (date, points) in samples {
        let path = dir.join(format!("{date}.json"));
        let mut rows: Map<i64, f64> = load(&path)?;
        rows.extend(points);
        save(&path, &rows)?;
    }
    Ok(())
}
pub fn heart_rate(root: &Path, date: NaiveDate) -> Result<Vec<Value>> {
    let native=root.join(format!("bridge/pulse/{date}.json"));
    let rows: Map<i64, f64> = if native.is_file() {load(&native)?} else {load(&root.join(format!("heart-rate/{date}.json")))?};
    Ok(rows
        .into_iter()
        .filter(|(ms, _)| {
            DateTime::from_timestamp_millis(*ms).is_some_and(|t| day(t) == date && t <= Utc::now())
        })
        .map(|(ms, bpm)| json!([ms, bpm]))
        .collect())
}
// Only replay successfully imported originals. Never replay their aggregate totals.
pub fn backfill_pulse(root: &Path) -> Result<()> {
    let dir = root.join("originals");
    let marker = root.join("heart-rate/index-v1.ok");
    if marker.exists() {
        return Ok(());
    }
    let status = root.join("progress.txt");
    if dir.exists() {
        write(&status, "正在索引 Apple Watch 历史心率".as_bytes())?;
        let mut paths = fs::read_dir(dir)?
            .map(|e| e.map(|x| x.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        paths.sort();
        for p in paths {
            let Some(ext @ ("zip" | "xml" | "json")) = p.extension().and_then(|e| e.to_str())
            else {
                continue;
            };
            if !p.with_extension(format!("{ext}.ok")).exists() {
                continue;
            }
            if ext == "json" {
                let mut b = apple::Builder::default();
                b.add_json(&p)?;
                b.index(root)?;
            } else {
                let h = apple::xml(&p, &status)?;
                index_pulse(root, &h.pulse)?;
            }
        }
        write(&status, "历史心率索引已完成".as_bytes())?;
    }
    write(&marker, b"ok")
}
pub fn run(root: &Path, input: Option<&Path>) -> Result<()> {
    for name in ["apple", "imports", "coros", "summary"] {
        fs::create_dir_all(root.join(name))?
    }
    let history = root.join("imports/health.json");
    let tcx = root.join("imports/tcx.json");
    let mut h: History = load(&history)?;
    let mut manual: Vec<Workout> = load(&tcx)?;
    let status = root.join("progress.txt");
    if let Some(p) = input {
        match p.extension().and_then(|x| x.to_str()) {
            Some("json") => {
                let mut b = apple::Builder::default();
                b.add_json(p)?;
                ensure!(b.valid());
                b.index(root)?;
                write(
                    &root.join("apple").join(p.file_name().unwrap()),
                    &fs::read(p)?,
                )?;
            }
            Some("tcx") => {
                let data = apple::xml(p, &status)?;
                ensure!(!data.workouts.is_empty());
                manual.extend(data.workouts);
                manual = merge(manual);
                save(&tcx, &manual)?
            }
            Some("xml" | "zip") => {
                let mut n = apple::xml(p, &status)?;
                ensure!(n.count > 0 || !n.workouts.is_empty());
                index_pulse(root, &n.pulse)?;
                if n.exported_at.is_some() && n.exported_at < h.exported_at {
                    std::mem::swap(&mut h, &mut n)
                }
                h.include(n);
                save(&history, &h)?
            }
            _ => anyhow::bail!("format"),
        }
    }
    write(&status, "正在计算恢复与长期趋势".as_bytes())?;
    let mut files = vec![];
    for e in fs::read_dir(root.join("apple"))? {
        let e = e?;
        if e.file_type()?.is_file()
            && e.path().extension().is_some_and(|x| x == "json")
            && !e.file_name().to_string_lossy().starts_with('.')
        {
            files.push(e.path())
        }
    }
    files.sort();
    let mut b = apple::Builder::default();
    let mut warnings = 0;
    for p in files.iter().rev() {
        if b.add_json(p).is_err() {
            warnings += 1
        }
    }
    b.apply(&mut h);
    bridge::apply(root, &mut h)?;
    let dir = root.join("coros");
    let db: Value = load(&dir.join("coros.json"))?;
    let mut loads = json!({});
    let mut training = json!({});
    let mut workouts = vec![];
    if let Some(days) = db["daily"].as_object() {
        for (d, row) in days {
            for k in ["短期负荷", "长期负荷", "负荷比"] {
                if row[k].is_number() {
                    loads[d][k] = row[k].clone()
                }
            }
        }
    }
    if let Some(records) = db["activities"].as_object() {
        for (k, v) in records {
            let mut v = v.clone();
            let t = DateTime::from_timestamp_millis(
                (v["start"].as_f64().ok_or(anyhow::anyhow!("start"))? * 1000.) as i64,
            )
            .ok_or(anyhow::anyhow!("date"))?;
            v["start"] = json!(t);
            let mut w: Workout = serde_json::from_value(v)?;
            if let Some(id) = k
                .strip_prefix("coros-")
                .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
            {
                w.coros_kind = db["ids"][id].as_u64();
                let e = extra(&dir, id, &w);
                if !e["details"].is_null() || e["laps"] != json!([]) || e["exercises"].is_array() {
                    training[t.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)] = e
                }
            }
            workouts.push(w)
        }
    }
    workouts.extend(manual);
    workouts.append(&mut h.workouts);
    let workouts = merge(workouts);
    let summary = root.join("summary");
    let (insights, sleep) = insights::compute(&h);
    let mut units = json!({});
    for row in h.daily.values() {
        for name in row.keys() {
            if let Some(u) = apple::unit(name) {
                units[name] = json!(u)
            }
        }
    }
    let report = root.join("report.json");
    if root.join("scope.json").exists() {
        let scope = get(&root.join("scope.json"))?;
        let (daily, units, workouts) = crate::mcp::filter(
            &scope,
            &json!(h.daily),
            &units,
            &json!(workouts),
            Local::now().date_naive(),
            366,
        )?;
        save(
            &report,
            &json!({"scope":scope,"daily":daily,"units":units,"workouts":workouts,"timezone":iana_time_zone::get_timezone().unwrap_or_else(|_|"UTC".into()),"generated":Utc::now()}),
        )?;
    } else if report.exists() {
        fs::remove_file(report)?
    }
    let recaps = recap::build(&dir, &db, &workouts, &h.daily, &training);
    save(&summary.join("sleep.json"), &sleep)?;
    save(&summary.join("training.json"), &training)?;
    save(&summary.join("loads.json"), &loads)?;
    save(
        &summary.join("overview.json"),
        &json!({"daily":h.daily,"workouts":workouts,"units":units,"insights":insights,"recaps":recaps}),
    )?;
    write(
        &status,
        if warnings == 0 {
            "已更新".into()
        } else {
            format!("已更新 · {warnings} 项需检查")
        }
        .as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    use std::path::PathBuf;
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp() -> Temp {
        Temp(std::env::temp_dir().join(crate::service::random()))
    }
    #[test]
    fn watch_pulse_ingest_and_backfill() -> Result<()> {
        let temp = temp();
        let root = &temp.0;
        let file = root.join("originals/watch.xml");
        let xml = r#"<HealthData><Record type="HKQuantityTypeIdentifierHeartRate" sourceName="Apple Watch" unit="count/min" startDate="2025-01-01 06:00:00 +0000" endDate="2025-01-01 06:00:00 +0000" value="72"/><Record type="HKQuantityTypeIdentifierHeartRate" sourceName="iPhone" unit="count/min" startDate="2025-01-01 06:01:00 +0000" endDate="2025-01-01 06:01:00 +0000" value="91"/></HealthData>"#;
        write(&file, xml.as_bytes())?;
        write(&file.with_extension("xml.ok"), b"ok")?;
        backfill_pulse(root)?;
        let t = DateTime::parse_from_rfc3339("2025-01-01T06:00:00Z")?.to_utc();
        let date = day(t);
        assert_eq!(
            heart_rate(root, date)?,
            vec![json!([t.timestamp_millis(), 72.])]
        );
        let next = root.join("new.json");
        save(
            &next,
            &json!({"schema":2,"batches":{"HeartRate":{"source":"Apple Watch\nApple Watch","start":"2025-01-01T06:00:00Z\n2025-01-01T06:01:00Z","end":"2025-01-01T06:00:00Z\n2025-01-01T06:01:00Z","value":"72\n75","unit":"count/min\ncount/min"}}}),
        )?;
        run(root, Some(&next))?;
        run(root, Some(&next))?;
        assert_eq!(heart_rate(root, date)?.len(), 2);
        assert_eq!(heart_rate(root, date)?[1][1], 75.);
        Ok(())
    }
    #[test]
    fn watch_only_and_duplicates() -> Result<()> {
        let tmp = temp();
        let r = &tmp.0;
        let data = json!({"schema":2,"batches":{"StepCount":{"source":"Apple Watch\niPhone","start":"2026-01-03T08:00:00Z\n2026-01-03T08:00:00Z","end":"2026-01-03T08:02:00Z\n2026-01-03T08:02:00Z","value":"123\n987","unit":"count\ncount"}}});
        for name in ["1.json", "2.json"] {
            let f = r.join(name);
            save(&f, &data)?;
            run(r, Some(&f))?
        }
        let v = get(&r.join("summary/overview.json"))?;
        assert_eq!(v["daily"]["2026-01-03"]["步数"], 123.);
        let bad = r.join("bad.json");
        save(
            &bad,
            &json!({"schema":2,"batches":{"StepCount":{"value":"1\n2","start":"2026-01-01T00:00:00Z","source":"Apple Watch"}}}),
        )?;
        assert!(run(r, Some(&bad)).is_err());
        assert!(!r.join("apple/bad.json").exists());
        Ok(())
    }
    #[test]
    fn zip_and_tcx() -> Result<()> {
        let tmp = temp();
        let r = &tmp.0;
        fs::create_dir_all(r)?;
        let z = r.join("export.zip");
        let mut archive = zip::ZipWriter::new(fs::File::create(&z)?);
        archive.start_file(
            "apple_health_export/导出.xml",
            zip::write::SimpleFileOptions::default(),
        )?;
        archive.write_all(br#"<HealthData><Record type="HKQuantityTypeIdentifierHeartRateVariabilitySDNN" startDate="2026-01-01 12:00:00 +0800" endDate="2026-01-01 12:01:00 +0800" sourceName="Apple Watch" value="0.054" unit="s"/></HealthData>"#)?;
        archive.finish()?;
        run(r, Some(&z))?;
        let f = r.join("run.tcx");
        write(&f,br#"<TrainingCenterDatabase><Activities><Activity Sport="Running"><Id>2026-01-01T10:00:00Z</Id><Lap><TotalTimeSeconds>600</TotalTimeSeconds><DistanceMeters>2000</DistanceMeters><AverageHeartRateBpm><Value>120</Value></AverageHeartRateBpm></Lap></Activity></Activities></TrainingCenterDatabase>"#)?;
        run(r, Some(&f))?;
        let v = get(&r.join("summary/overview.json"))?;
        assert_eq!(v["daily"]["2026-01-01"]["HRV"], 54.);
        assert_eq!(v["workouts"][0]["km"], 2.);
        assert_eq!(v["workouts"][0]["bpm"], 120.);
        Ok(())
    }
}
