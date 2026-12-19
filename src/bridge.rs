// Phone batches are durable before acknowledgment. A separate finish request
// rebuilds derived data once after a sequence of paged HealthKit queries.
use super::*;
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub finish: bool,
    samples: Vec<Sample>,
    deleted: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    id: String,
    kind: String,
    start: i64,
    end: i64,
    value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    workout: Option<Session>,
}
#[derive(Serialize, Deserialize)]
struct Session {
    sport: String,
    km: Option<f64>,
    bpm: Option<f64>,
    kcal: Option<f64>,
}

fn identifier(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn stamp(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms).unwrap()
}
impl Sample {
    fn valid(&self) -> bool {
        if !identifier(&self.id)
            || self.start < 0
            || self.start > self.end
            || self.end > 4_102_444_800_000
            || self.value.abs() >= 1e10
        {
            return false;
        }
        if let Some(w) = &self.workout {
            return self.kind == "Workout"
                && self.value > 0.
                && self.value <= 60. * 24. * 30.
                && !w.sport.is_empty()
                && w.sport.len() <= 80
                && [w.km, w.bpm, w.kcal]
                    .into_iter()
                    .flatten()
                    .all(|x| (0.0..1e7).contains(&x));
        }
        if self.kind == "SleepAnalysis" {
            return self.end > self.start
                && self.end - self.start <= 172800000
                && (1.0..=5.0).contains(&self.value)
                && self.value.fract() == 0.;
        }
        apple::METRICS.iter().any(|m| m.0 == self.kind)
    }
    fn month(&self) -> String {
        let t = stamp(self.start);
        let d = if self.kind == "SleepAnalysis" {
            wake(t)
        } else {
            day(t)
        };
        d.format("%Y-%m").to_string()
    }
}
impl Batch {
    pub fn valid(&self) -> bool {
        let n = self.samples.len() + self.deleted.len();
        self.finish == (n == 0)
            && n <= 10000
            && self.samples.iter().all(Sample::valid)
            && self.deleted.iter().all(|s| identifier(s))
    }
}
fn months(dir: &Path) -> Result<Vec<String>> {
    let mut names = vec![];
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            names.push(path.file_stem().unwrap().to_string_lossy().to_string());
        }
    }
    names.sort();
    Ok(names)
}
type Rows = Map<String, Sample>;
pub fn store(root: &Path, batch: Batch) -> Result<()> {
    ensure!(batch.valid() && !batch.finish);
    let dir = root.join("bridge/months");
    fs::create_dir_all(&dir)?;
    let mut changes = Map::<String, Vec<Sample>>::new();
    for sample in batch.samples {
        changes.entry(sample.month()).or_default().push(sample);
    }
    // HKDeletedObject supplies a UUID but no date. Consult monthly id lists
    // before opening large raw shards; missing indexes are rebuilt on retry.
    let deleted: HashSet<_> = batch.deleted.into_iter().collect();
    if !deleted.is_empty() {
        for month in months(&dir)? {
            let ids = dir.join(format!("{month}.ids"));
            if !ids.exists()
                || fs::read_to_string(ids)?
                    .lines()
                    .any(|id| deleted.contains(id))
            {
                changes.entry(month).or_default();
            }
        }
    }
    write(&root.join("bridge/dirty"), b"1")?;
    for (month, added) in changes {
        let path = dir.join(format!("{month}.json"));
        let ids = path.with_extension("ids");
        let mut rows: Rows = load(&path)?;
        for item in added {
            rows.insert(item.id.clone(), item);
        }
        rows.retain(|id, _| !deleted.contains(id));
        write(&path.with_extension("dirty"), b"1")?;
        if ids.exists() {
            fs::remove_file(&ids)?;
        }
        save(&path, &rows)?;
        let mut list = String::new();
        for id in rows.keys() {
            list.push_str(id);
            list.push('\n');
        }
        write(&ids, list.as_bytes())?;
    }
    Ok(())
}

fn rebuild(dir: &Path, month: &str) -> Result<History> {
    let path = dir.join(format!("{month}.json"));
    let mut builder = apple::Builder::default();
    let mut sessions = vec![];
    for (_, item) in load::<Rows>(&path)? {
        let start = stamp(item.start);
        if let Some(w) = item.workout {
            sessions.push(Workout {
                start,
                source: "Apple Watch".into(),
                sport: w.sport,
                km: w.km,
                bpm: w.bpm,
                kcal: w.kcal,
                minutes: item.value,
                date_only: None,
                coros_kind: None,
            });
        } else {
            let iso = |t: DateTime<Utc>| {
                t.with_timezone(&Local)
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, false)
            };
            builder.add(
                &item.kind,
                &iso(start),
                &iso(stamp(item.end)),
                &item.value.to_string(),
                "Apple Watch",
                "",
                false,
            );
        }
    }
    let mut result = builder.finish();
    result.workouts = sessions;
    let pulse = dir.parent().unwrap().join("pulse");
    for n in 1..=31 {
        let Ok(d) = format!("{month}-{n:02}").parse::<NaiveDate>() else {
            continue;
        };
        let p = pulse.join(format!("{d}.json"));
        if let Some(points) = result.pulse.get(&d) {
            save(&p, points)?;
        } else if p.exists() {
            fs::remove_file(p)?;
        }
    }
    save(&path.with_extension("cache"), &result)?;
    let dirty = path.with_extension("dirty");
    if dirty.exists() {
        fs::remove_file(dirty)?;
    }
    Ok(result)
}
pub(super) fn apply(root: &Path, h: &mut History) -> Result<()> {
    let dir = root.join("bridge/months");
    if !dir.is_dir() {
        return Ok(());
    }
    let mut native = History::default();
    for month in months(&dir)? {
        let cache = dir.join(format!("{month}.cache"));
        let part: History = if cache.with_extension("dirty").exists() || !cache.exists() {
            rebuild(&dir, &month)?
        } else {
            load(&cache)?
        };
        native.daily.extend(part.daily);
        native.hrv_series.extend(part.hrv_series);
        native.sleep_segments.extend(part.sleep_segments);
        native.workouts.extend(part.workouts);
        native.count += part.count;
    }
    if native.count == 0 && native.sleep_segments.is_empty() && native.workouts.is_empty() {
        return Ok(());
    }
    // The same Watch may already be present in an XML export or Shortcut.
    // Use one source per metric/day, never sum their overlapping samples.
    let has = |d: NaiveDate, key: &str| {
        native
            .daily
            .get(&d.to_string())
            .is_some_and(|r| r.contains_key(key))
    };
    h.sleep_segments.retain(|s| !has(wake(s.start), "睡眠"));
    h.hrv_series.retain(|ts, _| {
        ts.parse()
            .ok()
            .and_then(|t| DateTime::from_timestamp(t, 0))
            .is_none_or(|t| !has(day(t), "HRV"))
    });
    for (date, row) in &native.daily {
        if row.contains_key("睡眠")
            && let Some(old) = h.daily.get_mut(date)
        {
            for stage in ["深睡", "核心睡眠", "快速眼动"] {
                old.remove(stage);
            }
        }
    }
    native.watch_only = h.watch_only;
    h.include(native);
    Ok(())
}
