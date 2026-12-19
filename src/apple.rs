use super::*;
use quick_xml::{Reader, events::Event};
use std::{
    collections::{HashMap, HashSet},
    io::{BufReader, Read},
};
pub(super) const METRICS: &[(&str, &str, &str, &str)] = &[
    ("StepCount", "步数", "count", "sum"),
    ("ActiveEnergyBurned", "活动能量", "kcal", "sum"),
    ("BasalEnergyBurned", "静息能量", "kcal", "sum"),
    ("AppleExerciseTime", "锻炼", "min", "sum"),
    ("AppleStandTime", "站立", "min", "sum"),
    ("FlightsClimbed", "爬楼", "count", "sum"),
    ("DistanceWalkingRunning", "步行与跑步", "km", "sum"),
    ("DistanceCycling", "骑行距离", "km", "sum"),
    ("DistanceSwimming", "游泳距离", "m", "sum"),
    ("RestingHeartRate", "静息心率", "count/min", "avg"),
    ("HeartRate", "平均心率", "count/min", "avg"),
    ("WalkingHeartRateAverage", "步行心率", "count/min", "avg"),
    ("HeartRateVariabilitySDNN", "HRV", "ms", "avg"),
    ("OxygenSaturation", "血氧", "%", "avg"),
    ("RespiratoryRate", "呼吸频率", "count/min", "avg"),
    ("VO2Max", "最大摄氧量", "ml/kg*min", "avg"),
    ("HeartRateRecoveryOneMinute", "心率恢复", "count/min", "avg"),
    ("AppleSleepingWristTemperature", "睡眠腕温", "degC", "avg"),
    ("BodyTemperature", "体温", "degC", "avg"),
    ("BodyMass", "体重", "kg", "last"),
    ("BodyFatPercentage", "体脂率", "%", "last"),
    ("BodyMassIndex", "BMI", "count", "last"),
    ("LeanBodyMass", "瘦体重", "kg", "last"),
    ("Height", "身高", "cm", "last"),
    ("BloodPressureSystolic", "收缩压", "mmHg", "avg"),
    ("BloodPressureDiastolic", "舒张压", "mmHg", "avg"),
    ("BloodGlucose", "血糖", "mg/dL", "avg"),
    ("RunningPower", "跑步功率", "W", "avg"),
    ("RunningSpeed", "跑步速度", "m/s", "avg"),
    ("RunningStrideLength", "跑步步长", "m", "avg"),
    ("RunningGroundContactTime", "触地时间", "ms", "avg"),
    ("RunningVerticalOscillation", "垂直振幅", "cm", "avg"),
    ("CyclingPower", "骑行功率", "W", "avg"),
    ("CyclingCadence", "骑行踏频", "count/min", "avg"),
    ("WalkingSpeed", "步行速度", "m/s", "avg"),
    ("DietaryWater", "饮水", "ml", "sum"),
    ("DietaryEnergyConsumed", "摄入能量", "kcal", "sum"),
];
pub(super) fn unit(n: &str) -> Option<&'static str> {
    if matches!(n, "睡眠" | "核心睡眠" | "快速眼动" | "深睡") {
        Some("h")
    } else {
        METRICS.iter().find(|m| m.1 == n).map(|m| m.2)
    }
}
fn date(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S %z"))
        .ok()
        .map(|d| d.to_utc())
}
fn number(s: &str, u: &str, target: &str) -> Option<f64> {
    let n = s
        .trim()
        .split(|c: char| !c.is_ascii_digit() && !".,+-，".contains(c))
        .next()?
        .replace([',', '，'], "")
        .parse::<f64>()
        .ok()?;
    if !n.is_finite() || n.abs() >= 1e10 {
        return None;
    }
    let u = u.trim().to_lowercase();
    if u.is_empty() || u.eq_ignore_ascii_case(target) {
        return Some(if target == "%" && n > 0. && n < 1. {
            100. * n
        } else {
            n
        });
    }
    Some(match (u.as_str(), target) {
        ("bpm" | "次/分" | "次/分钟" | "beats/min" | "breaths/min", "count/min")
        | ("次" | "步" | "层" | "flights" | "楼层" | "步数", "count")
        | ("千卡" | "大卡" | "calories" | "cal", "kcal")
        | ("分钟" | "分", "min")
        | ("毫秒", "ms")
        | ("公斤" | "千克", "kg")
        | ("公里" | "千米", "km")
        | ("米", "m")
        | ("°c", "degC")
        | (
            "ml/(kg*min)" | "ml/kg/min" | "ml/min·kg" | "ml/kg·min" | "毫升/千克/分钟",
            "ml/kg*min",
        ) => n,
        ("mi" | "英里", "km") => n * 1.609344,
        ("m" | "米", "km") => n / 1000.,
        ("km", "m") | ("s", "ms") | ("l", "ml") => n * 1000.,
        ("m", "cm") => n * 100.,
        ("ft", "cm") => n * 30.48,
        ("in", "cm") => n * 2.54,
        ("lb" | "lbs" | "磅", "kg") => n * 0.45359237,
        ("kj", "kcal") => n / 4.184,
        ("km/hr" | "km/h", "m/s") => n / 3.6,
        ("degf" | "°f", "degC") => (n - 32.) / 1.8,
        ("sec" | "s", "min") => n / 60.,
        _ => return None,
    })
}
fn watch(s: &str) -> bool {
    s.to_lowercase()
        .replace(char::is_whitespace, "")
        .contains("applewatch")
}
#[derive(Default)]
struct Bucket {
    count: u64,
    sum: f64,
    last: String,
    totals: Row,
}
#[derive(Default)]
pub(super) struct Builder {
    h: History,
    groups: Map<String, Map<&'static str, Bucket>>,
    sleep: Map<&'static str, Vec<(DateTime<Utc>, DateTime<Utc>)>>,
    latest: Map<String, Map<&'static str, DateTime<Utc>>>,
    seen: HashSet<(String, String, String, String)>,
}
impl Builder {
    pub(super) fn valid(&self) -> bool {
        self.h.count > 0 || !self.h.sleep_segments.is_empty()
    }
    pub(super) fn add(
        &mut self,
        label: &str,
        s: &str,
        e: &str,
        v: &str,
        source: &str,
        u: &str,
        shortcut: bool,
    ) {
        if label == "SleepAnalysis" {
            let (Some(a), Some(b)) = (date(s), date(e)) else {
                return;
            };
            if a >= b || b - a > Duration::days(2) {
                return;
            }
            let stage = match v
                .replace("HKCategoryValueSleepAnalysis", "")
                .replace(' ', "")
                .to_lowercase()
                .as_str()
            {
                "awake" | "清醒" | "清醒时间" | "2" => "清醒",
                "asleepdeep" | "deep" | "深度睡眠" | "深睡" | "4" => "深睡",
                "asleepcore" | "core" | "核心睡眠" | "3" => "核心睡眠",
                "asleeprem" | "rem" | "快速眼动" | "快速动眼睡眠" | "快速动眼" | "快速眼动睡眠"
                | "5" => "快速眼动",
                "asleep" | "asleepunspecified" | "睡着" | "入睡" | "睡眠" | "已入睡" | "1" => {
                    "睡眠"
                }
                _ => return,
            };
            if stage != "睡眠" {
                self.h.sleep_segments.push(Segment {
                    start: a,
                    end: b,
                    stage: stage.into(),
                })
            }
            if stage == "清醒" {
                return;
            }
            if stage != "睡眠" {
                self.sleep.entry(stage).or_default().push((a, b))
            }
            self.sleep.entry("睡眠").or_default().push((a, b));
            if shortcut {
                for k in [stage, "睡眠"] {
                    let t = self
                        .latest
                        .entry(wake(a).to_string())
                        .or_default()
                        .entry(k)
                        .or_insert(b);
                    *t = (*t).max(b)
                }
            }
        } else {
            let Some(&(_, name, target, op)) = METRICS.iter().find(|m| m.0 == label) else {
                return;
            };
            let Some(n) = number(v, u, target) else {
                self.h.skipped += 1;
                return;
            };
            let Some(d) = s.get(..10) else { return };
            if label == "HeartRate"
                && n > 0.
                && let Some(t) = date(s)
            {
                self.h
                    .pulse
                    .entry(day(t))
                    .or_default()
                    .insert(t.timestamp_millis(), n);
            }
            if name == "HRV"
                && n > 0.
                && let Some(t) = date(s)
            {
                self.h.hrv_series.insert(t.timestamp().to_string(), n);
            }
            let g = self
                .groups
                .entry(d.into())
                .or_default()
                .entry(name)
                .or_default();
            match op {
                "sum" => *g.totals.entry(source.into()).or_default() += n,
                "last" => {
                    if s >= g.last.as_str() {
                        g.last = s.into();
                        g.sum = n
                    }
                }
                _ => {
                    g.count += 1;
                    g.sum += n
                }
            }
            if shortcut && let Some(b) = date(e) {
                let t = self
                    .latest
                    .entry(d.into())
                    .or_default()
                    .entry(name)
                    .or_insert(b);
                *t = (*t).max(b)
            }
        }
        self.h.count += 1;
    }
    pub(super) fn add_json(&mut self, p: &Path) -> Result<()> {
        let v = get(p)?;
        let schema = v["schema"].as_u64().unwrap_or(0);
        let mut rows = vec![];
        for (k, b) in v["batches"].as_object().ok_or(anyhow::anyhow!("batches"))? {
            if schema == 1 {
                for row in b.as_array().ok_or(anyhow::anyhow!("rows"))? {
                    let [s, e, x, src, u] = ["start", "end", "value", "source", "unit"]
                        .map(|key| row[key].as_str().unwrap_or(""));
                    ensure!(row["source"].is_string());
                    rows.push((k, s, e, x, src, u));
                }
            } else {
                ensure!(schema == 2 && b.is_object());
                if b == &json!({}) {
                    continue;
                }
                ensure!(b["source"].is_string() && b["value"].is_string());
                let [s, e, x, mut src, mut u] =
                    ["start", "end", "value", "source", "unit"].map(|key| {
                        b[key]
                            .as_str()
                            .unwrap_or("")
                            .split('\n')
                            .map(|v| v.trim_end_matches('\r'))
                            .collect::<Vec<_>>()
                    });
                if k == "SleepAnalysis" && b["source"] == "" {
                    src = vec![""; s.len()]
                }
                if b["unit"].is_null() {
                    u = vec![""; s.len()]
                }
                ensure!(
                    [e.len(), x.len(), src.len(), u.len()]
                        .iter()
                        .all(|n| *n == s.len())
                );
                for i in 0..s.len() {
                    rows.push((k, s[i], e[i], x[i], src[i], u[i]))
                }
            }
        }
        for (k, s, e, v, src, u) in rows {
            if !(watch(src) || k == "SleepAnalysis" && src.is_empty()) {
                continue;
            }
            if !matches!((date(s),date(e)),(Some(a),Some(b)) if b>=a) {
                self.h.skipped += 1;
                continue;
            }
            if self
                .seen
                .insert((k.clone(), s.into(), e.into(), src.into()))
            {
                self.add(k, s, e, v, src, u, true)
            }
        }
        Ok(())
    }
    pub(super) fn finish(mut self) -> History {
        self.h.watch_only = true;
        for (d, g) in self.groups {
            for (k, b) in g {
                let n = b
                    .totals
                    .into_values()
                    .reduce(f64::max)
                    .unwrap_or(b.sum / b.count.max(1) as f64);
                self.h
                    .daily
                    .entry(d.clone())
                    .or_default()
                    .insert(k.into(), round(n));
            }
        }
        for (k, mut ranges) in self.sleep {
            ranges.sort();
            let mut last = DateTime::UNIX_EPOCH;
            let mut totals = Row::new();
            for (a, b) in ranges {
                let mut t = a.max(last);
                while t < b {
                    let d = wake(t);
                    let end = b.min(noon(d));
                    if end <= t {
                        break;
                    }
                    *totals.entry(d.to_string()).or_default() +=
                        (end - t).num_milliseconds() as f64 / 3600000.;
                    t = end;
                }
                last = last.max(b)
            }
            for (d, n) in totals {
                self.h
                    .daily
                    .entry(d)
                    .or_default()
                    .insert(k.into(), round(n));
            }
        }
        self.h
    }
    pub(super) fn index(&self, root: &Path) -> Result<()> {
        index_pulse(root, &self.h.pulse)
    }
    pub(super) fn apply(mut self, h: &mut History) {
        let latest = std::mem::take(&mut self.latest);
        let mut n = self.finish();
        if let Some(c) = h.exported_at {
            for (d, r) in &mut n.daily {
                r.retain(|k, v| {
                    let Some(old) = h.daily.get(d).and_then(|r| r.get(k)) else {
                        return true;
                    };
                    let total =
                        unit(k) == Some("h") || METRICS.iter().any(|m| m.1 == k && m.3 == "sum");
                    latest
                        .get(d)
                        .and_then(|row| row.get(k.as_str()))
                        .is_some_and(|t| *t > c)
                        && (!total || *v >= *old)
                })
            }
        }
        h.include(n)
    }
}
pub(super) fn xml(p: &Path, status: &Path) -> Result<History> {
    let f = fs::File::open(p)?;
    if p.extension().is_some_and(|e| e == "zip") {
        write(status, "正在解压".as_bytes())?;
        let mut z = zip::ZipArchive::new(f)?;
        let ids = z
            .file_names()
            .enumerate()
            .filter(|(_, n)| {
                n.to_lowercase().ends_with(".xml")
                    && !n.to_lowercase().contains("cda")
                    && !n.contains("__MACOSX")
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        ensure!(ids.len() == 1);
        let file = z.by_index(ids[0])?;
        let size = file.size();
        ensure!(size <= 32u64 << 30);
        parse(file, size, status, false)
    } else {
        let size = f.metadata()?.len();
        parse(f, size, status, p.extension().is_some_and(|e| e == "tcx"))
    }
}
fn parse(input: impl Read, size: u64, status: &Path, tcx: bool) -> Result<History> {
    let mut reader = Reader::from_reader(BufReader::new(input));
    let mut buf = Vec::new();
    let mut b = Builder::default();
    let mut stack = Vec::<String>::new();
    let mut root = false;
    let mut active: Option<Workout> = None;
    let mut text = String::new();
    let (
        mut start,
        mut sport,
        mut sec,
        mut meters,
        mut kcal,
        mut hr,
        mut weight,
        mut lap,
        mut pulse,
    ) = (None, "其他", 0., 0., 0., 0., 0., 0., 0.);
    let mut last = 0;
    loop {
        let event = reader.read_event_into(&mut buf)?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(el) | Event::Empty(el) => {
                let tag = String::from_utf8(el.local_name().as_ref().to_vec())?;
                if stack.is_empty() {
                    ensure!(
                        !root
                            && tag
                                == if tcx {
                                    "TrainingCenterDatabase"
                                } else {
                                    "HealthData"
                                }
                    );
                    root = true
                }
                if !empty {
                    stack.push(tag.clone());
                    ensure!(stack.len() < 256)
                }
                text.clear();
                if matches!(
                    tag.as_str(),
                    "Record"
                        | "Workout"
                        | "WorkoutStatistics"
                        | "ExportDate"
                        | "Me"
                        | "Activity"
                        | "Lap"
                ) {
                    let mut fields = HashMap::new();
                    for a in el.attributes().with_checks(false) {
                        let a = a?;
                        fields.insert(a.key.0, a.unescape_value()?);
                    }
                    let val = |k: &str| fields.get(k.as_bytes()).map(|x| x.as_ref()).unwrap_or("");
                    let kind = val("type")
                        .trim_start_matches("HKQuantityTypeIdentifier")
                        .trim_start_matches("HKCategoryTypeIdentifier");
                    match tag.as_str() {
                        "Activity" if tcx => {
                            start = None;
                            sport = match val("Sport") {
                                "Running" => "跑步",
                                "Biking" => "骑行",
                                "Swimming" => "游泳",
                                "Walking" => "步行",
                                _ => "其他",
                            };
                            (sec, meters, kcal, hr, weight) = (0., 0., 0., 0., 0.)
                        }
                        "Lap" if tcx => {
                            lap = 0.;
                            pulse = 0.;
                            start = start.or_else(|| date(val("StartTime")))
                        }
                        _ if tcx => {}
                        "ExportDate" => b.h.exported_at = date(val("value")),
                        "Me" => {
                            if let Ok(birth) = val("HKCharacteristicTypeIdentifierDateOfBirth")
                                .parse::<NaiveDate>()
                                && let Some(age) = Local::now().date_naive().years_since(birth)
                                && age <= 120
                            {
                                let sex = match val("HKCharacteristicTypeIdentifierBiologicalSex") {
                                    "HKBiologicalSexMale" => "male",
                                    "HKBiologicalSexFemale" => "female",
                                    _ => "",
                                };
                                if !sex.is_empty() {
                                    b.h.profile = Some(json!({"age":age,"sex":sex}))
                                }
                            }
                        }
                        "Record" => {
                            let src = val("sourceName");
                            let dev = val("device");
                            if watch(src)
                                || dev.contains("model:Watch")
                                || dev.contains("hardware:Watch")
                            {
                                b.add(
                                    kind,
                                    val("startDate"),
                                    val("endDate"),
                                    val("value"),
                                    src,
                                    val("unit"),
                                    false,
                                )
                            }
                        }
                        "Workout" => {
                            if let (Some(a), Some(end)) =
                                (date(val("startDate")), date(val("endDate")))
                                && end >= a
                            {
                                let name = match val("workoutActivityType")
                                    .trim_start_matches("HKWorkoutActivityType")
                                {
                                    "Running" => "跑步",
                                    "Cycling" => "骑行",
                                    "Walking" => "步行",
                                    "Swimming" => "游泳",
                                    "Hiking" => "徒步",
                                    "Yoga" => "瑜伽",
                                    "TraditionalStrengthTraining" => "力量",
                                    "FunctionalStrengthTraining" => "功能训练",
                                    "Rowing" => "划船",
                                    "HighIntensityIntervalTraining" => "间歇训练",
                                    _ => "其他",
                                };
                                let w = Workout {
                                    coros_kind: None,
                                    start: a,
                                    sport: name.into(),
                                    source: "Apple 健康".into(),
                                    minutes: round(
                                        number(val("duration"), val("durationUnit"), "min")
                                            .unwrap_or((end - a).num_seconds() as f64 / 60.),
                                    ),
                                    km: number(
                                        val("totalDistance"),
                                        val("totalDistanceUnit"),
                                        "km",
                                    ),
                                    kcal: number(
                                        val("totalEnergyBurned"),
                                        val("totalEnergyBurnedUnit"),
                                        "kcal",
                                    ),
                                    bpm: None,
                                    date_only: None,
                                };
                                if empty {
                                    b.h.workouts.push(w)
                                } else {
                                    active = Some(w)
                                }
                            }
                        }
                        "WorkoutStatistics" => {
                            if let Some(w) = active.as_mut() {
                                let u = val("unit");
                                if kind.starts_with("Distance") {
                                    w.km = number(val("sum"), u, "km").map(round).or(w.km)
                                }
                                if kind == "ActiveEnergyBurned" {
                                    w.kcal = number(val("sum"), u, "kcal")
                                }
                                if kind == "HeartRate" {
                                    w.bpm = number(val("average"), u, "count/min")
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::Text(t) if tcx => text.push_str(&t.decode()?),
            Event::End(_) => {
                let tag = stack.pop().ok_or(anyhow::anyhow!("xml"))?;
                if tcx {
                    let parent = stack.last().map(String::as_str).unwrap_or("");
                    let n = text
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|x| *x > 0. && *x < 1e9)
                        .unwrap_or(0.);
                    match (tag.as_str(), parent) {
                        ("Id", "Activity") => start = date(text.trim()),
                        ("TotalTimeSeconds", "Lap") => lap = n,
                        ("DistanceMeters", "Lap") => meters += n,
                        ("Calories", "Lap") => kcal += n,
                        ("Value", "AverageHeartRateBpm") if n < 300. => pulse = n,
                        ("Lap", _) => {
                            sec += lap;
                            if pulse > 0. {
                                weight += lap;
                                hr += lap * pulse
                            }
                        }
                        ("Activity", _) => {
                            ensure!(sec > 0.);
                            b.h.workouts.push(Workout {
                                coros_kind: None,
                                start: start.ok_or(anyhow::anyhow!("tcx"))?,
                                sport: sport.into(),
                                source: "COROS TCX".into(),
                                minutes: round(sec / 60.),
                                km: (meters > 0.).then(|| round(meters / 1000.)),
                                bpm: (weight > 0.).then(|| round(hr / weight)),
                                kcal: (kcal > 0.).then_some(kcal),
                                date_only: None,
                            })
                        }
                        _ => {}
                    }
                } else if tag == "Workout"
                    && let Some(w) = active.take()
                {
                    b.h.workouts.push(w)
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
        let pos = reader.buffer_position();
        if pos > last + 8_000_000 {
            last = pos;
            write(
                status,
                format!("正在解析 {}% · {} 条", pos * 100 / size.max(1), b.h.count).as_bytes(),
            )?
        }
    }
    ensure!(stack.is_empty() && root);
    Ok(b.finish())
}
