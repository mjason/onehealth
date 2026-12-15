use super::*;
fn median(mut a: Vec<f64>) -> f64 {
    a.sort_by(f64::total_cmp);
    (a[a.len() / 2] + a[(a.len() - 1) / 2]) / 2.
}
pub(super) fn compute(h: &History) -> (Value, Value) {
    let now = Local::now().date_naive();
    let key = |i: i64| (now - Duration::days(i)).to_string();
    let mut sleep = Map::<String, Vec<Value>>::new();
    let mut nights = Map::<String, Vec<f64>>::new();
    let mut hr: Vec<_> = h
        .hrv_series
        .iter()
        .filter_map(|(t, n)| Some((DateTime::from_timestamp(t.parse().ok()?, 0)?, *n)))
        .collect();
    hr.sort_by_key(|v| v.0);
    let mut idx = 0;
    for s in &h.sleep_segments {
        if s.end <= s.start || s.end - s.start > Duration::days(2) {
            continue;
        }
        let mut d = wake(s.start);
        while noon(d - Duration::days(1)) < s.end {
            let lower = noon(d - Duration::days(1));
            let begin = (s.start.max(lower) - lower).num_minutes();
            let end = round_min(s.end.min(noon(d)) - lower).max(begin + 1);
            sleep
                .entry(d.to_string())
                .or_default()
                .push(json!({"begin":begin,"end":end,"stage":s.stage}));
            d += Duration::days(1)
        }
        if s.stage == "清醒" {
            continue;
        }
        while idx < hr.len() && hr[idx].0 < s.end {
            let (t, n) = hr[idx];
            if t >= s.start && n > 0. {
                nights.entry(wake(t).to_string()).or_default().push(n)
            }
            idx += 1
        }
    }
    let mut rows = vec![];
    for i in 0..=180 {
        let d = key(i);
        let val = |name: &str| {
            h.daily
                .get(&d)?
                .get(name)
                .copied()
                .filter(|v| *v > 0. && (name != "睡眠" || *v <= 24.))
        };
        rows.push([
            nights.remove(&d).filter(|a| a.len() >= 3).map(median),
            val("静息心率"),
            val("睡眠"),
            val("步数"),
        ])
    }
    let mut out = json!({"date":key(0),"scores":{}});
    if let Some(v) = rows[0][0] {
        out["nightHRV"] = json!(round(v))
    }
    for i in 0..28 {
        let base: Vec<_> = rows[i + 1..=i + 28]
            .iter()
            .filter(|r| r[..3].iter().all(Option::is_some))
            .collect();
        if i == 0 {
            out["baselineDays"] = json!(base.len())
        }
        let [Some(hrv), Some(pulse), Some(hours), _] = rows[i] else {
            continue;
        };
        if base.len() < 7 {
            continue;
        }
        let rank = |j: usize, v: f64| {
            (3.5 + base
                .iter()
                .map(|r| {
                    let x = r[j].unwrap();
                    if x < v {
                        1.
                    } else if x == v {
                        0.5
                    } else {
                        0.
                    }
                })
                .sum::<f64>())
                / (base.len() + 7) as f64
        };
        let week = rows[i..i + 7]
            .iter()
            .filter_map(|r| r[0])
            .collect::<Vec<_>>();
        let h = if week.len() >= 4 { median(week) } else { hrv };
        let rest = rows[i..i + 3]
            .iter()
            .map(|r| r[2])
            .sum::<Option<f64>>()
            .map(|v| v / 3.)
            .unwrap_or(hours);
        let score = 40. * ((rank(0, hrv) + rank(0, h)) / 2.)
            + 30. * (1. - rank(1, pulse))
            + 30. * ((rank(2, hours) + rank(2, rest)) / 2.);
        out["scores"][key(i as i64)] = json!(score.round() as i64);
    }
    let period = |start, end| {
        let mut sum = [0.; 3];
        let mut count = 0;
        for r in &rows[start..end] {
            if let [_, Some(a), Some(b), Some(c)] = *r {
                count += 1;
                sum[0] += a;
                sum[1] += b;
                sum[2] += c
            }
        }
        (count, sum.map(|v| v / count.max(1) as f64))
    };
    let (n, a) = period(1usize, 31usize);
    let (m, b) = period(31, 181);
    out["recentDays"] = json!(n);
    out["earlierDays"] = json!(m);
    if n >= 21 && m >= 21 {
        out["pace"] = json!(round(
            ((a[0] / b[0]) * (b[1].min(7.) / a[1].min(7.)) * (b[2].min(8000.) / a[2].min(8000.)))
                .cbrt()
        ))
    }
    (out, json!(sleep))
}
fn round_min(d: Duration) -> i64 {
    (d.num_milliseconds() as f64 / 60000.).round() as i64
}
