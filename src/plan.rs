use super::*;
use anyhow::{Context, Result, ensure};
use chrono::{Datelike, Days, NaiveDate};
use gateway::Gateway;
use sha2::{Digest, Sha256};

pub const GUIDE: &str = "高驰仅支持今天。先调用 coros=today（code 写 export default {}，若同时写已沉淀模块或数据计算代码会一并返回在 codeResult），读取近 3 次跑步复盘、28 天基线、近 7 天记录与今日高驰日历。休息时不生成草案，已有安排不重复排课。确认训练后再调用 coros=draft，code 可直接顶层 import 代码库模块（如 ./hr_zones.js）动态计算目标区间，最后 export default {date:data.today,sport:1,name:'课程名称',description:'训练说明',reason:'依据记录解释原因和数据缺口，仅本地展示',sections:[[1,2,300,1,133,145],[2,2,1500,1,145,157],[4,2,300,1,133,145]]}。sport: 1跑步 2骑行 5越野。每段为 [段类型(1热身2训练3恢复4冷身), 目标类型(1=米, 2=秒, 3=爬升米), 正整数目标量, 强度(1心率2配速4功率), ...]: 注意按时间跑步第二项必须是 2（秒，如 5 分钟=300 秒写 [1,2,300,...]），按距离米第二项才是 1；5 项末尾传设备区间号(1–6/1–7)，6 项末尾传绝对上下界(bpm、秒/公里或瓦，如 [2,2,1200,1,144,157]，单值两端相同)；无强度目标只给前 3 项。间歇组为 [重复次数, [[训练段],[恢复段]]]。越野只按距离或爬升，跑步骑行只按距离或时间，骑行不设配速。名称说明用简洁中文，不含私人病史，一次仅生成一份草案，不支持修改已有课程。";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Course {
    date: NaiveDate,
    reason: String,
    sport: u32,
    name: String,
    description: String,
    sections: Vec<Value>,
}
fn text(s: &str, max: usize) -> Result<&str> {
    ensure!(
        !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control),
        "名称或说明为空、过长或含控制字符"
    );
    Ok(s)
}
fn stamp(d: NaiveDate) -> i32 {
    d.year() * 10000 + d.month() as i32 * 100 + d.day() as i32
}
fn section(v: &Value, sport: u32, nested: bool) -> Result<Value> {
    let a = v.as_array().context("分段需要数组")?;
    let num = |i: usize| {
        a.get(i)
            .and_then(Value::as_u64)
            .context("分段参数须为非负整数")
    };
    if a.len() == 2 && !nested {
        let n = num(0)?;
        let sets = a[1].as_array().context("间歇组需要分段")?;
        ensure!(
            (1..=20).contains(&n) && (1..=20).contains(&sets.len()),
            "间歇重复次数或分段数不合法"
        );
        let sets = sets
            .iter()
            .map(|s| section(s, sport, true))
            .collect::<Result<Vec<_>>>()?;
        return Ok(json!({"intervalGroup":true,"repeats":n,"sets":sets}));
    }
    ensure!(matches!(a.len(), 3 | 5 | 6), "普通段应为 3、5 或 6 个整数");
    let (kind, target, val) = (num(0)?, num(1)?, num(2)?);
    ensure!(
        matches!(kind, 1..=4) && (!nested || matches!(kind, 2 | 3)),
        "间歇组只允许训练和恢复段"
    );
    ensure!(
        target == 1
            || (target == 2 && sport != 5)
            || (target == 3 && sport == 5 && matches!(kind, 2 | 3)),
        "运动与分段目标不匹配"
    );
    ensure!((1..=1_000_000).contains(&val), "分段目标量不合法");
    let mut r = json!({"sectionType":kind,"targetType":target,"targetValue":val});
    if a.len() > 3 {
        let ty = num(3)?;
        ensure!(
            matches!(ty, 1 | 2 | 4) && !(sport == 2 && ty == 2),
            "强度类型不支持"
        );
        r["intensityType"] = json!(ty);
        if a.len() == 5 {
            let zone = num(4)?;
            ensure!(
                if ty == 4 {
                    sport == 2 && (1..=7).contains(&zone)
                } else {
                    (1..=6).contains(&zone)
                },
                "强度区间不合法"
            );
            r["sectionIntensity"] = json!(zone);
        } else {
            let range = match ty {
                1 => 30..=240,
                2 => 120..=1499,
                _ => 10..=2000,
            };
            ensure!(
                range.contains(&num(4)?) && range.contains(&num(5)?),
                "强度范围超限"
            );
            r["intensityValueStart"] = a[4].clone();
            r["intensityValueEnd"] = a[5].clone();
        }
    }
    Ok(r)
}
pub struct Prepared {
    pub args: Value,
    pub day: NaiveDate,
}
pub fn prepare(v: &Value, today: NaiveDate) -> Result<Prepared> {
    let c: Course = serde_json::from_value(v.clone())
        .context("请按规范提供 date、sport、name、description、reason 和 sections")?;
    ensure!(c.date == today, "只能安排今天的训练");
    ensure!(matches!(c.sport, 1 | 2 | 5), "只支持跑步、骑行和越野跑");
    ensure!((1..=40).contains(&c.sections.len()), "课程须有 1–40 个分段");
    text(&c.reason, 400)?;
    let sections = c
        .sections
        .iter()
        .map(|v| section(v, c.sport, false))
        .collect::<Result<Vec<_>>>()?;
    let args = json!({"date":stamp(today).to_string(),"course":{"sportType":c.sport,"courseName":text(&c.name,100)?,"courseDescription":text(&c.description,300)?,"sections":sections}});
    Ok(Prepared { args, day: today })
}

fn display(raw: &str) -> String {
    regex::Regex::new(r"(?i)\b(?:plan\s*id|idInPlan|workout\s*id)\b\s*[:=]?\s*\d+|\b\d{12,}\b")
        .unwrap()
        .replace_all(raw, "")
        .to_string()
}
async fn schedule(g: &Gateway, date: NaiveDate) -> Result<String> {
    let day = stamp(date).to_string();
    g.call(
        "queryTrainingSchedule",
        &json!({"startDate":day,"endDate":day}),
    )
    .await
}
fn describe(calendar: &str) -> String {
    if calendar.starts_with("No training schedule") {
        "高驰今天暂无已排训练".into()
    } else {
        format!(
            "请核对今天的已有安排，新增课程会叠加。\n{}",
            display(calendar)
        )
    }
}
fn signals(data: &Value, today: NaiveDate) -> Value {
    let mut days = vec![];
    for i in (0..7).rev() {
        let d = (today - Days::new(i)).to_string();
        let health = &data["daily"][&d];
        let workouts = data["workouts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|w| w["day"] == d)
            .map(|w| json!({"sport":w["sport"],"minutes":w["minutes"],"km":w["km"],"bpm":w["bpm"]}))
            .collect::<Vec<_>>();
        days.push(json!({"date":d,"睡眠小时":health["睡眠"],"HRV":health["HRV"],"静息心率":health["静息心率"],"恢复估算":data["insights"]["scores"][&d],"负荷":data["loads"][&d],"训练":workouts}));
    }
    let mut baseline = json!({});
    for key in ["睡眠", "HRV", "静息心率"] {
        let mut values = (1..=28)
            .filter_map(|i| data["daily"][(today - Days::new(i)).to_string()][key].as_f64())
            .filter(|n| *n > 0.)
            .collect::<Vec<_>>();
        values.sort_by(f64::total_cmp);
        let n = values.len();
        let midpoint = (n > 0).then(|| engine::round((values[n / 2] + values[(n - 1) / 2]) / 2.));
        baseline[key] = json!({
            "days":n, "windowDays":28, "unit":match key{"睡眠"=>"小时","HRV"=>"ms",_=>"bpm"},
            "sampleMedian": midpoint,
            "baselineReady":n>=14,
            "说明":match midpoint{
                None=>"没有有效记录".to_owned(),
                Some(v) if n<14=>format!("{n}/28 天有效，样本中位数为 {v}，仅供参考，未达到个人基线门槛"),
                Some(v)=>format!("{n}/28 天有效，个人基线中位数为 {v}")
            }
        });
    }
    let mut recent=data["workouts"].as_array().into_iter().flatten().filter_map(|w|{
        let d=w["day"].as_str()?.parse::<NaiveDate>().ok()?;
        if d>today || d<today-Days::new(27) || !w["sport"].as_str()?.contains('跑'){return None}
        let start=w["start"].as_str()?;
        let recap=data["recaps"][start].as_str()?;
        Some(json!({"day":d,"start":start,"sport":w["sport"],"corosKind":w["corosKind"],"km":w["km"],"minutes":w["minutes"],"bpm":w["bpm"],"recap":recap}))
    }).collect::<Vec<_>>();
    recent.sort_by(|a, b| b["start"].as_str().cmp(&a["start"].as_str()));
    recent.truncate(3);
    json!({"recent":days,"baseline28":baseline,"recentRuns":recent})
}
pub fn fingerprint(data: &Value, today: NaiveDate) -> String {
    format!("{:x}", Sha256::digest(signals(data, today).to_string()))
}
pub async fn today(s: &Config, data: &Value, day: NaiveDate) -> Value {
    let calendar = async {
        let _lock = s.svc.coros_lock.try_lock()?;
        let g = Gateway::new().await?;
        let raw = schedule(&g, day).await?;
        Ok::<_, anyhow::Error>(describe(&raw).chars().take(1600).collect::<String>())
    }
    .await
    .unwrap_or_else(|_| "今天的高驰日历不可用，不能假设为空。".into());
    let mut result = signals(data, day);
    result["today"] = json!(day);
    result["calendar"] = json!(calendar);
    result
}
impl Prepared {
    pub async fn review(&self, g: &Gateway) -> Result<(String, String)> {
        let calendar = schedule(g, self.day).await?;
        let hash = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&json!([
                g.identity()?,
                self.args,
                calendar
            ]))?)
        );
        Ok((hash, describe(&calendar)))
    }
}
pub fn receipt(raw: &str) -> Value {
    let s = raw.to_lowercase();
    let success = [
        "successfully created",
        "workout created",
        "created scheduled workout",
        "已创建",
        "创建成功",
        "保存成功",
    ]
    .iter()
    .any(|k| s.contains(k))
        && ![
            "failed",
            "error",
            "not created",
            "unsuccess",
            "失败",
            "未创建",
        ]
        .iter()
        .any(|k| s.contains(k));
    json!({"state":if success{"sent"}else{"unknown"},"message":if success{"已写入高驰日历"}else{"请先在高驰日历核对写入结果"}})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value {
        json!({"date":"2026-01-12","name":"训练","description":"按分段执行","reason":"仅供本地展示","sport":1,
 "sections":[[1,2,300,1,1],[3,[[2,1,400,2,270,290],[3,2,90,1,2]]],[4,2,300]]})
    }
    #[test]
    fn only_today() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 12).unwrap();
        let v = example();
        for other in [day - Days::new(1), day + Days::new(1)] {
            assert!(prepare(&v, other).is_err())
        }
        let args = prepare(&v, day).unwrap().args;
        assert_eq!(args["date"], "20260112");
        assert_eq!(
            args["course"]["sections"][1]["sets"][0],
            json!({"sectionType":2,"targetType":1,"targetValue":400,"intensityType":2,"intensityValueStart":270,"intensityValueEnd":290})
        );
        assert_eq!(args["course"]["sections"][1]["repeats"], 3);
        assert!(!args.to_string().contains("仅供本地展示"));
        assert!(args["course"].get("dayNo").is_none());
        let mut extra = v;
        extra["planInfo"] = json!({});
        assert!(prepare(&extra, day).is_err());
    }
    #[test]
    fn invalid_segments() {
        for v in [
            json!([1, 1, 0]),
            json!([2, 2, 10, 1, 8]),
            json!([21, [[2, 2, 20]]]),
            json!([2, [[1, 1, 500]]]),
            json!([2, [[2, [[2, 2, 60]]]]]),
        ] {
            assert!(section(&v, 1, false).is_err());
        }
        assert!(section(&json!([2, 2, 60]), 5, false).is_err());
        assert!(section(&json!([2, 1, 100, 2, 2]), 2, false).is_err());
    }
    #[test]
    fn today_uses_prior_baseline_and_recent_recaps() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 12).unwrap();
        let mut data = json!({"daily":{},"workouts":[],"recaps":{}});
        for i in [0, 1, 3, 6, 10, 30] {
            let d = day - Days::new(i);
            let start = format!("{d}T00:00:00Z");
            data["workouts"]
                .as_array_mut()
                .unwrap()
                .push(json!({"start":start,"day":d,"sport":"跑步"}));
            data["recaps"][start] = json!(format!("复盘{i}"));
        }
        for i in 1..=28 {
            data["daily"][(day - Days::new(i)).to_string()] = json!({"静息心率":65});
        }
        data["daily"][day.to_string()] = json!({"静息心率":70});
        for i in 1..=12 {
            data["daily"][(day - Days::new(i)).to_string()]["睡眠"] = json!(7.5);
        }
        let report = signals(&data, day);
        assert_eq!(report["baseline28"]["静息心率"]["sampleMedian"], 65.);
        assert_eq!(report["baseline28"]["静息心率"]["baselineReady"], true);
        assert!(report["baseline28"]["HRV"]["sampleMedian"].is_null());
        assert_eq!(report["baseline28"]["睡眠"]["baselineReady"], false);
        assert_eq!(report["baseline28"]["睡眠"]["sampleMedian"], 7.5);
        assert_eq!(report["baseline28"]["睡眠"]["days"], 12);
        assert_eq!(report["recentRuns"].as_array().unwrap().len(), 3);
        assert_eq!(report["recentRuns"][0]["recap"], "复盘0");
        assert_eq!(report["recent"][6]["静息心率"], 70);
        let hash = fingerprint(&data, day);
        data["recaps"]["2026-01-12T00:00:00Z"] = json!("更新");
        assert_ne!(hash, fingerprint(&data, day));
    }
    #[test]
    fn check_relevant_changes() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 12).unwrap();
        let mut data = json!({"daily":{}});
        let initial = fingerprint(&data, day);
        data["daily"]["2026-01-12"] = json!({"步数":1234});
        assert_eq!(initial, fingerprint(&data, day));
        data["daily"]["2026-01-12"]["睡眠"] = json!(7.5);
        assert_ne!(initial, fingerprint(&data, day));
        assert_eq!(receipt("No workout created. Error")["state"], "unknown");
        assert_eq!(receipt("Workout created successfully")["state"], "sent");
    }
}
