// Structured ACSM & NSCA-CSCS Adaptive Coaching Profile:
// Athlete Screening, Flexible Weekly Stimulus Budget (no rigid weekday lock-in),
// Daily Adaptive Check-in & Decisions, Injury Traffic-Light Tracker, Benchmarks, and Logs.
use super::*;
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
    pub athlete: Athlete,
    pub plan: TrainingPlan,
    pub daily: Vec<DailyDecision>,
    pub injuries: Vec<Injury>,
    pub benchmarks: Vec<Benchmark>,
    pub logs: Vec<CoachLog>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Athlete {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight_updated: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub birth_year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_hr: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_hr_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hr_rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub experience: Option<String>,
    pub equipment: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekly_days: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_minutes: Option<u16>,
    pub preferences: Vec<String>,
    pub health_notes: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TrainingPlan {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_goal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_metric: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesocycle_focus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub week_start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekly_volume_target: Option<String>,
    pub weekly_budget: Vec<BudgetSlot>,
    pub rules: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct BudgetSlot {
    pub id: String,
    pub category: String,
    pub target_count: u8,
    pub done_count: u8,
    pub prescription: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex_note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DailyDecision {
    pub date: String,
    pub readiness: String,
    pub context: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_used: Option<String>,
    pub session: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Injury {
    pub id: String,
    pub site: String,
    pub level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pain_score: Option<u8>,
    pub status: String,
    pub since: String,
    pub updated: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restrictions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Benchmark {
    pub id: String,
    pub date: String,
    pub category: String,
    pub metric: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CoachLog {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub summary: String,
}

fn file(root: &Path) -> PathBuf {
    root.join("profile.json")
}

pub fn load(root: &Path) -> Profile {
    std::fs::read(file(root))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(root: &Path, profile: &Profile) -> Result<()> {
    engine::save(&file(root), profile)
}

pub fn is_empty(p: &Profile) -> bool {
    let a = &p.athlete;
    let t = &p.plan;
    a.height_cm.is_none()
        && a.weight_kg.is_none()
        && a.birth_year.is_none()
        && a.sex.is_none()
        && a.max_hr.is_none()
        && a.hr_rule.is_none()
        && a.experience.is_none()
        && a.equipment.is_empty()
        && a.weekly_days.is_none()
        && a.session_minutes.is_none()
        && a.preferences.is_empty()
        && a.health_notes.is_empty()
        && t.primary_goal.is_none()
        && t.phase.is_none()
        && t.weekly_budget.is_empty()
        && p.daily.is_empty()
        && p.injuries.is_empty()
        && p.benchmarks.is_empty()
        && p.logs.is_empty()
}

// Compact view injected into each turn's metadata so the coach always has
// athlete basics, flexible weekly stimulus budget, recent daily check-ins,
// active injuries, and benchmarks even after conversation compaction.
pub fn brief(p: &Profile) -> Value {
    if is_empty(p) {
        return json!({"status": "未建档"});
    }
    let active_injuries: Vec<_> = p
        .injuries
        .iter()
        .filter(|x| x.status != "resolved")
        .take(8)
        .collect();
    let recent_daily: Vec<_> = p.daily.iter().rev().take(7).collect();
    let recent_benchmarks: Vec<_> = p.benchmarks.iter().rev().take(6).collect();
    let recent_logs: Vec<_> = p.logs.iter().rev().take(4).collect();
    let mut out = json!({
        "athlete": p.athlete,
        "plan": p.plan,
    });
    if !recent_daily.is_empty() {
        out["recentDaily"] = json!(recent_daily);
    }
    if !active_injuries.is_empty() {
        out["activeInjuries"] = json!(active_injuries);
    }
    if !recent_benchmarks.is_empty() {
        out["recentBenchmarks"] = json!(recent_benchmarks);
    }
    if !recent_logs.is_empty() {
        out["recentLogs"] = json!(recent_logs);
    }
    out
}

pub fn tool() -> Value {
    json!({
        "type": "function",
        "name": "coach_profile",
        "description": "登记或更新用户的长期健康与动态训练档案表（ACSM 健康筛查与基础参数、NSCA 阶段目标与弹性周刺激配额、每日动态定课与确认记录、伤病疼痛交通灯跟踪、NSCA 基准测试成绩、教练日志）。支持用 action='save' 在单次调用中同时提交多个板块。周计划采用“刺激配额预算”而非写死星期几，每天结合睡眠/心率/负荷/出差/心态与用户动态定课并登记。仅登记用户明确提供、确认或基于真实记录核算的内容，绝不编造参数。",
        "parameters": {
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["save", "update_athlete", "set_plan", "log_daily", "upsert_injury", "log_benchmark", "log_note", "reset_week", "delete_item"],
                    "description": "操作类型：save（推荐，一次可同时传 athlete/plan/daily/injury/benchmark/note）；或单项 update_athlete / set_plan / log_daily / upsert_injury / log_benchmark / log_note / reset_week（开启新一周并清零本周配额完成数）/ delete_item。"
                },
                "athlete": {
                    "type": "object",
                    "description": "基础与 ACSM 筛查档案，仅传需更新字段，未传字段保留。",
                    "properties": {
                        "heightCm": {"type": "number"},
                        "weightKg": {"type": "number"},
                        "weightUpdated": {"type": "string", "description": "YYYY-MM-DD，省略用今天"},
                        "birthYear": {"type": "integer"},
                        "sex": {"type": "string"},
                        "maxHr": {"type": "integer"},
                        "maxHrSource": {"type": "string"},
                        "hrRule": {"type": "string"},
                        "experience": {"type": "string"},
                        "equipment": {"type": "array", "items": {"type": "string"}},
                        "weeklyDays": {"type": "integer"},
                        "sessionMinutes": {"type": "integer"},
                        "preferences": {"type": "array", "items": {"type": "string"}},
                        "healthNotes": {"type": "array", "items": {"type": "string"}}
                    },
                    "additionalProperties": false
                },
                "plan": {
                    "type": "object",
                    "description": "阶段周期目标与弹性周刺激配额（不绑死星期几）。传入 weeklyBudget 时替换整套配额。",
                    "properties": {
                        "primaryGoal": {"type": "string"},
                        "targetDate": {"type": "string"},
                        "targetMetric": {"type": "string"},
                        "phase": {"type": "string"},
                        "mesocycleFocus": {"type": "string"},
                        "weekStart": {"type": "string", "description": "本周起始日 YYYY-MM-DD"},
                        "weeklyVolumeTarget": {"type": "string", "description": "如 15–20 km 或 140–160 分钟"},
                        "weeklyBudget": {
                            "type": "array",
                            "description": "本周要拿到的核心训练刺激配额（如 有氧基础×2、质量刺激×1、力量防伤×2），每天按真实状态动态选用",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "id": {"type": "string"},
                                    "category": {"type": "string", "enum": ["有氧基础", "质量刺激", "长距离", "力量防伤", "恢复/交叉"]},
                                    "targetCount": {"type": "integer", "minimum": 1, "maximum": 7},
                                    "doneCount": {"type": "integer", "minimum": 0, "maximum": 7},
                                    "prescription": {"type": "string", "description": "该刺激类别的标准执行方案"},
                                    "flexNote": {"type": "string", "description": "黄灯微疲劳、出差或限时时的弹性替代方案"}
                                },
                                "required": ["category", "targetCount", "prescription"],
                                "additionalProperties": false
                            }
                        },
                        "rules": {"type": "array", "items": {"type": "string"}, "description": "动态排课约束，如 两条质量课间隔≥48h / 出差无跑台改自重力量或户外"}
                    },
                    "additionalProperties": false
                },
                "daily": {
                    "type": "object",
                    "description": "action=log_daily 或 save 时提供：登记或更新某天（默认今天）的动态定课与确认状态。同日期会原地更新。若 status=done 且首次标记完成，会自动给对应 slotUsed 的周配额 doneCount + 1。",
                    "properties": {
                        "date": {"type": "string", "description": "YYYY-MM-DD，省略用今天"},
                        "readiness": {"type": "string", "enum": ["绿灯", "黄灯", "红灯"]},
                        "context": {"type": "string", "description": "当日五维综合校验摘要（睡眠/HRV/RHR/负荷 + 行程/心态/时间/痛感）"},
                        "slotUsed": {"type": "string", "description": "消耗的本周配额类别，如 有氧基础 / 质量刺激 / 长距离 / 力量防伤 / 恢复/交叉 / 主动休息"},
                        "session": {"type": "string", "description": "当日建议或已确认的最终训练方案"},
                        "status": {"type": "string", "enum": ["proposed", "confirmed", "done", "skipped"]},
                        "feedback": {"type": "string", "description": "可选，用户当下补充或练后体感反馈"}
                    },
                    "required": ["readiness", "context", "session", "status"],
                    "additionalProperties": false
                },
                "injury": {
                    "type": "object",
                    "description": "登记或更新伤病/疼痛状态（按 id 或同部位 site 原地更新）。",
                    "properties": {
                        "id": {"type": "string"},
                        "site": {"type": "string"},
                        "level": {"type": "string", "enum": ["绿灯", "黄灯", "红灯"]},
                        "painScore": {"type": "integer", "minimum": 0, "maximum": 10},
                        "status": {"type": "string", "enum": ["active", "monitoring", "resolved"]},
                        "since": {"type": "string"},
                        "restrictions": {"type": "string"},
                        "notes": {"type": "string"}
                    },
                    "required": ["site"],
                    "additionalProperties": false
                },
                "benchmark": {
                    "type": "object",
                    "description": "登记 NSCA 测试或周期能力基准。",
                    "properties": {
                        "date": {"type": "string"},
                        "category": {"type": "string", "enum": ["有氧", "阈值", "力量", "爆发力", "肌耐力", "身体成分", "其他"]},
                        "metric": {"type": "string"},
                        "value": {"type": "string"},
                        "protocol": {"type": "string"},
                        "notes": {"type": "string"}
                    },
                    "required": ["category", "metric", "value"],
                    "additionalProperties": false
                },
                "note": {
                    "type": "object",
                    "description": "记录关键教练跟踪结论、周期复盘或计划调整。",
                    "properties": {
                        "date": {"type": "string"},
                        "kind": {"type": "string", "enum": ["建档", "复盘", "调整", "反馈", "恢复"]},
                        "summary": {"type": "string"}
                    },
                    "required": ["kind", "summary"],
                    "additionalProperties": false
                },
                "weekStart": {
                    "type": "string",
                    "description": "action=reset_week 时可选，指定新一周起始日 YYYY-MM-DD（省略则用本周周一）。"
                },
                "delete": {
                    "type": "object",
                    "description": "action=delete_item 时提供。",
                    "properties": {
                        "section": {"type": "string", "enum": ["injuries", "benchmarks", "logs", "daily", "budget"]},
                        "id": {"type": "string", "description": "条目 id（daily 传日期 YYYY-MM-DD，budget 传 slot id 或留空清空配额）"}
                    },
                    "required": ["section"],
                    "additionalProperties": false
                }
            },
            "required": ["action"],
            "additionalProperties": false
        }
    })
}

fn clean_text(raw: &str, max_chars: usize, label: &str) -> Result<String> {
    let s = raw.trim();
    ensure!(!s.is_empty(), "{label}不能为空");
    ensure!(s.chars().count() <= max_chars, "{label}过长（上限 {max_chars} 字）");
    ensure!(
        !s.chars().any(|c| c.is_control() && c != '\n'),
        "{label}包含非法控制字符"
    );
    ensure!(
        !s.contains("sk-") && !s.contains("密码") && !s.contains("密钥"),
        "请勿在档案中保存密钥或密码"
    );
    Ok(s.to_owned())
}

fn opt_text(v: Option<&Value>, max_chars: usize, label: &str) -> Result<Option<String>> {
    match v {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(String::new())),
        Some(val) => {
            let s = val.as_str().with_context(|| format!("{label}应为字符串"))?;
            if s.trim().is_empty() {
                Ok(Some(String::new()))
            } else {
                Ok(Some(clean_text(s, max_chars, label)?))
            }
        }
    }
}

fn clean_list(v: &Value, max_items: usize, max_chars: usize, label: &str) -> Result<Vec<String>> {
    let arr = v.as_array().with_context(|| format!("{label}应为数组"))?;
    ensure!(arr.len() <= max_items, "{label}最多 {max_items} 项");
    let mut out = Vec::new();
    for item in arr {
        let s = item.as_str().with_context(|| format!("{label}项应为字符串"))?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = clean_text(trimmed, max_chars, label)?;
        if !out.contains(&cleaned) {
            out.push(cleaned);
        }
    }
    Ok(out)
}

fn clean_date(raw: Option<&str>, fallback: &str) -> Result<String> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(fallback.to_owned()),
        Some(s) => {
            s.parse::<chrono::NaiveDate>()
                .with_context(|| format!("日期应为 YYYY-MM-DD：{s}"))?;
            Ok(s.to_owned())
        }
    }
}

fn monday_of(day: &str) -> String {
    use chrono::Datelike;
    day.parse::<chrono::NaiveDate>()
        .map(|d| (d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64)).to_string())
        .unwrap_or_else(|_| day.to_owned())
}

fn next_id(prefix: &str, existing: &[&str]) -> String {
    for n in 1..10000 {
        let candidate = format!("{prefix}-{n}");
        if !existing.contains(&candidate.as_str()) {
            return candidate;
        }
    }
    format!("{prefix}-{}", &service::random()[..8])
}

fn adjust_budget(plan: &mut TrainingPlan, date: &str, category: Option<&str>, delta: i8) {
    let Some(cat) = category else {
        return;
    };
    if let Some(start) = plan.week_start.as_deref()
        && date < start
    {
        return;
    }
    if delta > 0 {
        let idx = plan
            .weekly_budget
            .iter()
            .position(|s| s.category == cat && s.done_count < s.target_count)
            .or_else(|| plan.weekly_budget.iter().position(|s| s.category == cat));
        if let Some(i) = idx {
            let slot = &mut plan.weekly_budget[i];
            slot.done_count = slot.done_count.saturating_add(1).min(7);
        }
    } else if delta < 0 {
        let idx = plan
            .weekly_budget
            .iter()
            .rposition(|s| s.category == cat && s.done_count > 0);
        if let Some(i) = idx {
            let slot = &mut plan.weekly_budget[i];
            slot.done_count = slot.done_count.saturating_sub(1);
        }
    }
}

pub fn apply(profile: &mut Profile, args: &Value, today: &str) -> Result<Value> {
    let action = args["action"].as_str().context("缺少 action")?;
    if action == "save" {
        let mut next = profile.clone();
        let mut summaries = Vec::new();
        for (key, sub_action) in [
            ("athlete", "update_athlete"),
            ("plan", "set_plan"),
            ("daily", "log_daily"),
            ("injury", "upsert_injury"),
            ("benchmark", "log_benchmark"),
            ("note", "log_note"),
        ] {
            if args.get(key).is_some_and(Value::is_object) {
                let r = apply(&mut next, &json!({"action": sub_action, key: args[key]}), today)?;
                if let Some(s) = r["summary"].as_str() {
                    summaries.push(s.to_owned());
                }
            }
        }
        ensure!(
            !summaries.is_empty(),
            "save 至少需要提供 athlete/plan/daily/injury/benchmark/note 之一"
        );
        *profile = next;
        return Ok(json!({
            "saved": "profile",
            "action": "save",
            "summary": summaries.join("；"),
            "profile": brief(profile)
        }));
    }
    let summary = match action {
        "update_athlete" => {
            let obj = args["athlete"].as_object().context("缺少 athlete 参数")?;
            let a = &mut profile.athlete;
            let mut changed = Vec::new();
            if let Some(v) = obj.get("heightCm") {
                if v.is_null() {
                    a.height_cm = None;
                } else {
                    let n = v.as_f64().context("heightCm 应为数字")?;
                    ensure!((100.0..=250.0).contains(&n), "身高范围应为 100–250 cm");
                    a.height_cm = Some(engine::round(n));
                }
                changed.push("身高");
            }
            if let Some(v) = obj.get("weightKg") {
                if v.is_null() {
                    a.weight_kg = None;
                    a.weight_updated = None;
                } else {
                    let n = v.as_f64().context("weightKg 应为数字")?;
                    ensure!((25.0..=250.0).contains(&n), "体重范围应为 25–250 kg");
                    a.weight_kg = Some(engine::round(n));
                    a.weight_updated = Some(clean_date(
                        obj.get("weightUpdated").and_then(Value::as_str),
                        today,
                    )?);
                }
                changed.push("体重");
            }
            if let Some(v) = obj.get("birthYear") {
                if v.is_null() {
                    a.birth_year = None;
                } else {
                    let n = v.as_u64().context("birthYear 应为整数")?;
                    ensure!((1920..=2020).contains(&n), "出生年份超出范围");
                    a.birth_year = Some(n as u16);
                }
                changed.push("出生年份");
            }
            if let Some(s) = opt_text(obj.get("sex"), 16, "性别")? {
                a.sex = (!s.is_empty()).then_some(s);
                changed.push("性别");
            }
            if let Some(v) = obj.get("maxHr") {
                if v.is_null() {
                    a.max_hr = None;
                } else {
                    let n = v.as_u64().context("maxHr 应为整数")?;
                    ensure!((110..=230).contains(&n), "最大心率范围应为 110–230 bpm");
                    a.max_hr = Some(n as u16);
                }
                changed.push("最大心率");
            }
            if let Some(s) = opt_text(obj.get("maxHrSource"), 60, "最大心率来源")? {
                a.max_hr_source = (!s.is_empty()).then_some(s);
                changed.push("最大心率来源");
            }
            if let Some(s) = opt_text(obj.get("hrRule"), 140, "心率规则")? {
                a.hr_rule = (!s.is_empty()).then_some(s);
                changed.push("心率规则");
            }
            if let Some(s) = opt_text(obj.get("experience"), 80, "训练水平")? {
                a.experience = (!s.is_empty()).then_some(s);
                changed.push("训练水平");
            }
            if let Some(v) = obj.get("equipment") {
                a.equipment = clean_list(v, 16, 40, "器械与场地")?;
                changed.push("器械与场地");
            }
            if let Some(v) = obj.get("weeklyDays") {
                if v.is_null() {
                    a.weekly_days = None;
                } else {
                    let n = v.as_u64().context("weeklyDays 应为整数")?;
                    ensure!((1..=7).contains(&n), "每周训练天数应为 1–7");
                    a.weekly_days = Some(n as u8);
                }
                changed.push("每周可练天数");
            }
            if let Some(v) = obj.get("sessionMinutes") {
                if v.is_null() {
                    a.session_minutes = None;
                } else {
                    let n = v.as_u64().context("sessionMinutes 应为整数")?;
                    ensure!((10..=240).contains(&n), "单次训练时长应为 10–240 分钟");
                    a.session_minutes = Some(n as u16);
                }
                changed.push("单次时长");
            }
            if let Some(v) = obj.get("preferences") {
                a.preferences = clean_list(v, 16, 120, "训练偏好")?;
                changed.push("训练偏好");
            }
            if let Some(v) = obj.get("healthNotes") {
                a.health_notes = clean_list(v, 16, 140, "健康筛查备注")?;
                changed.push("健康筛查备注");
            }
            ensure!(!changed.is_empty(), "请至少提供一个要更新的基础档案字段");
            format!("已更新基础档案：{}", changed.join("、"))
        }
        "set_plan" => {
            let obj = args["plan"].as_object().context("缺少 plan 参数")?;
            let p = &mut profile.plan;
            let mut changed = Vec::new();
            if let Some(s) = opt_text(obj.get("primaryGoal"), 140, "核心目标")? {
                p.primary_goal = (!s.is_empty()).then_some(s);
                changed.push("核心目标");
            }
            if let Some(s) = opt_text(obj.get("targetDate"), 32, "目标日期")? {
                p.target_date = (!s.is_empty()).then_some(s);
                changed.push("目标日期");
            }
            if let Some(s) = opt_text(obj.get("targetMetric"), 120, "量化目标")? {
                p.target_metric = (!s.is_empty()).then_some(s);
                changed.push("量化目标");
            }
            if let Some(s) = opt_text(obj.get("phase"), 80, "周期阶段")? {
                p.phase = (!s.is_empty()).then_some(s);
                changed.push("周期阶段");
            }
            if let Some(s) = opt_text(obj.get("mesocycleFocus"), 180, "中周期重点")? {
                p.mesocycle_focus = (!s.is_empty()).then_some(s);
                changed.push("中周期重点");
            }
            if let Some(s) = obj.get("weekStart") {
                if s.is_null() {
                    p.week_start = None;
                } else {
                    p.week_start = Some(clean_date(s.as_str(), &monday_of(today))?);
                }
                changed.push("本周起始日");
            }
            if let Some(s) = opt_text(obj.get("weeklyVolumeTarget"), 80, "周容量目标")? {
                p.weekly_volume_target = (!s.is_empty()).then_some(s);
                changed.push("周容量目标");
            }
            if let Some(v) = obj.get("weeklyBudget") {
                let rows = v.as_array().context("weeklyBudget 应为数组")?;
                ensure!(rows.len() <= 8, "周刺激配额最多 8 项");
                let mut budget = Vec::new();
                for (i, row) in rows.iter().enumerate() {
                    let category = match row["category"].as_str() {
                        Some(c @ ("有氧基础" | "质量刺激" | "长距离" | "力量防伤" | "恢复/交叉")) => {
                            c.to_owned()
                        }
                        _ => anyhow::bail!("配额 category 应为 有氧基础/质量刺激/长距离/力量防伤/恢复/交叉"),
                    };
                    let target_count = row["targetCount"].as_u64().context("缺少 targetCount")?;
                    ensure!((1..=7).contains(&target_count), "targetCount 应为 1–7");
                    let done_count = row.get("doneCount").and_then(Value::as_u64).unwrap_or(0);
                    ensure!(done_count <= 7, "doneCount 应为 0–7");
                    let prescription = clean_text(
                        row["prescription"].as_str().context("缺少 prescription")?,
                        180,
                        "执行方案",
                    )?;
                    let flex_note =
                        opt_text(row.get("flexNote"), 160, "弹性替代")?.filter(|s| !s.is_empty());
                    let id = row
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| format!("slot-{}", i + 1));
                    budget.push(BudgetSlot {
                        id,
                        category,
                        target_count: target_count as u8,
                        done_count: done_count as u8,
                        prescription,
                        flex_note,
                    });
                }
                p.weekly_budget = budget;
                if p.week_start.is_none() {
                    p.week_start = Some(monday_of(today));
                }
                changed.push("本周刺激配额");
            }
            if let Some(v) = obj.get("rules") {
                p.rules = clean_list(v, 10, 140, "动态排课规则")?;
                changed.push("动态规则");
            }
            ensure!(!changed.is_empty(), "请至少提供一个训练计划字段");
            p.updated = Some(today.to_owned());
            format!("已更新周期目标与周配额：{}", changed.join("、"))
        }
        "log_daily" => {
            let obj = args["daily"].as_object().context("缺少 daily 参数")?;
            let date = clean_date(obj.get("date").and_then(Value::as_str), today)?;
            let readiness = match obj.get("readiness").and_then(Value::as_str) {
                Some(r @ ("绿灯" | "黄灯" | "红灯")) => r.to_owned(),
                _ => anyhow::bail!("readiness 应为 绿灯/黄灯/红灯"),
            };
            let status = match obj.get("status").and_then(Value::as_str) {
                Some(s @ ("proposed" | "confirmed" | "done" | "skipped")) => s.to_owned(),
                _ => anyhow::bail!("status 应为 proposed/confirmed/done/skipped"),
            };
            let context = clean_text(
                obj.get("context").and_then(Value::as_str).context("缺少 context")?,
                220,
                "当日综合校验",
            )?;
            let session = clean_text(
                obj.get("session").and_then(Value::as_str).context("缺少 session")?,
                220,
                "今日方案",
            )?;
            let slot_used =
                opt_text(obj.get("slotUsed"), 40, "配额类别")?.filter(|s| !s.is_empty());
            let feedback =
                opt_text(obj.get("feedback"), 200, "体感反馈")?.filter(|s| !s.is_empty());

            let (prev_done, prev_slot) = profile
                .daily
                .iter()
                .find(|d| d.date == date)
                .map(|d| (d.status == "done", d.slot_used.clone()))
                .unwrap_or((false, None));

            if let Some(existing) = profile.daily.iter_mut().find(|d| d.date == date) {
                existing.readiness = readiness.clone();
                existing.context = context;
                existing.slot_used = slot_used.clone();
                existing.session = session;
                existing.status = status.clone();
                if obj.get("feedback").is_some() {
                    existing.feedback = feedback;
                }
            } else {
                profile.daily.push(DailyDecision {
                    date: date.clone(),
                    readiness: readiness.clone(),
                    context,
                    slot_used: slot_used.clone(),
                    session,
                    status: status.clone(),
                    feedback,
                });
                profile.daily.sort_by(|a, b| a.date.cmp(&b.date));
                if profile.daily.len() > 21 {
                    let drop = profile.daily.len() - 21;
                    profile.daily.drain(0..drop);
                }
            }
            let now_done = status == "done";
            if prev_done && (!now_done || prev_slot != slot_used) {
                adjust_budget(&mut profile.plan, &date, prev_slot.as_deref(), -1);
            }
            if now_done && (!prev_done || prev_slot != slot_used) {
                adjust_budget(&mut profile.plan, &date, slot_used.as_deref(), 1);
            }
            let st_label = match status.as_str() {
                "proposed" => "待确认",
                "confirmed" => "已确认",
                "done" => "已完成",
                _ => "顺延/休息",
            };
            format!("已登记 {date} 动态定课（{readiness} · {st_label}）")
        }
        "reset_week" => {
            let start = clean_date(
                args.get("weekStart").and_then(Value::as_str),
                &monday_of(today),
            )?;
            for slot in &mut profile.plan.weekly_budget {
                slot.done_count = 0;
            }
            profile.plan.week_start = Some(start.clone());
            profile.plan.updated = Some(today.to_owned());
            format!("已开启新一周配额周期（始于 {start}）")
        }
        "upsert_injury" => {
            let obj = args["injury"].as_object().context("缺少 injury 参数")?;
            let site = clean_text(
                obj.get("site").and_then(Value::as_str).context("缺少部位 site")?,
                48,
                "部位",
            )?;
            let level = match obj.get("level").and_then(Value::as_str) {
                Some(l @ ("绿灯" | "黄灯" | "红灯")) => l.to_owned(),
                None => "黄灯".to_owned(),
                Some(_) => anyhow::bail!("level 应为 绿灯/黄灯/红灯"),
            };
            let status = match obj.get("status").and_then(Value::as_str) {
                Some(s @ ("active" | "monitoring" | "resolved")) => s.to_owned(),
                None => "active".to_owned(),
                Some(_) => anyhow::bail!("status 应为 active/monitoring/resolved"),
            };
            let pain_score = match obj.get("painScore") {
                None | Some(Value::Null) => None,
                Some(v) => {
                    let n = v.as_u64().context("painScore 应为 0–10 整数")?;
                    ensure!(n <= 10, "疼痛分应为 0–10");
                    Some(n as u8)
                }
            };
            let restrictions =
                opt_text(obj.get("restrictions"), 160, "训练限制")?.filter(|s| !s.is_empty());
            let notes = opt_text(obj.get("notes"), 200, "伤病备注")?.filter(|s| !s.is_empty());
            let req_id = obj
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(existing) = profile
                .injuries
                .iter_mut()
                .find(|x| req_id.is_some_and(|id| x.id == id) || x.site == site)
            {
                existing.site = site.clone();
                if obj.get("level").is_some() {
                    existing.level = level.clone();
                }
                if obj.get("painScore").is_some() {
                    existing.pain_score = pain_score;
                }
                if obj.get("status").is_some() {
                    existing.status = status.clone();
                }
                if let Some(since) = obj.get("since").and_then(Value::as_str) {
                    existing.since = clean_date(Some(since), today)?;
                }
                if obj.get("restrictions").is_some() {
                    existing.restrictions = restrictions;
                }
                if obj.get("notes").is_some() {
                    existing.notes = notes;
                }
                existing.updated = today.to_owned();
                format!("已更新伤病跟踪：{site}（{} · {}）", existing.level, existing.status)
            } else {
                ensure!(profile.injuries.len() < 24, "伤病记录已达上限（24 条），请先清理旧记录");
                let ids: Vec<&str> = profile.injuries.iter().map(|x| x.id.as_str()).collect();
                let id = next_id("inj", &ids);
                let since = clean_date(obj.get("since").and_then(Value::as_str), today)?;
                profile.injuries.push(Injury {
                    id,
                    site: site.clone(),
                    level: level.clone(),
                    pain_score,
                    status: status.clone(),
                    since,
                    updated: today.to_owned(),
                    restrictions,
                    notes,
                });
                format!("已登记伤病跟踪：{site}（{level} · {status}）")
            }
        }
        "log_benchmark" => {
            let obj = args["benchmark"].as_object().context("缺少 benchmark 参数")?;
            let category = match obj.get("category").and_then(Value::as_str) {
                Some(c @ ("有氧" | "阈值" | "力量" | "爆发力" | "肌耐力" | "身体成分" | "其他")) => {
                    c.to_owned()
                }
                _ => anyhow::bail!("category 不合法"),
            };
            let metric = clean_text(
                obj.get("metric").and_then(Value::as_str).context("缺少 metric")?,
                60,
                "测试项目",
            )?;
            let value = clean_text(
                obj.get("value").and_then(Value::as_str).context("缺少 value")?,
                60,
                "测试成绩",
            )?;
            let date = clean_date(obj.get("date").and_then(Value::as_str), today)?;
            let protocol =
                opt_text(obj.get("protocol"), 100, "测试口径")?.filter(|s| !s.is_empty());
            let notes = opt_text(obj.get("notes"), 160, "测试备注")?.filter(|s| !s.is_empty());
            let ids: Vec<&str> = profile.benchmarks.iter().map(|x| x.id.as_str()).collect();
            let id = next_id("bm", &ids);
            profile.benchmarks.push(Benchmark {
                id,
                date: date.clone(),
                category: category.clone(),
                metric: metric.clone(),
                value: value.clone(),
                protocol,
                notes,
            });
            if profile.benchmarks.len() > 64 {
                let drop = profile.benchmarks.len() - 64;
                profile.benchmarks.drain(0..drop);
            }
            format!("已登记测试基准：{date} {metric} = {value}（{category}）")
        }
        "log_note" => {
            let obj = args["note"].as_object().context("缺少 note 参数")?;
            let kind = match obj.get("kind").and_then(Value::as_str) {
                Some(k @ ("建档" | "复盘" | "调整" | "反馈" | "恢复")) => k.to_owned(),
                _ => anyhow::bail!("kind 应为 建档/复盘/调整/反馈/恢复"),
            };
            let summary = clean_text(
                obj.get("summary").and_then(Value::as_str).context("缺少 summary")?,
                240,
                "教练日志",
            )?;
            let date = clean_date(obj.get("date").and_then(Value::as_str), today)?;
            let ids: Vec<&str> = profile.logs.iter().map(|x| x.id.as_str()).collect();
            let id = next_id("log", &ids);
            profile.logs.push(CoachLog {
                id,
                date: date.clone(),
                kind: kind.clone(),
                summary: summary.clone(),
            });
            if profile.logs.len() > 30 {
                let drop = profile.logs.len() - 30;
                profile.logs.drain(0..drop);
            }
            format!("已记录教练日志（{kind}）：{summary}")
        }
        "delete_item" => {
            let obj = args["delete"].as_object().context("缺少 delete 参数")?;
            let section = obj.get("section").and_then(Value::as_str).context("缺少 section")?;
            let id = obj.get("id").and_then(Value::as_str).unwrap_or("");
            match section {
                "budget" => {
                    if id.is_empty() {
                        profile.plan.weekly_budget.clear();
                        profile.plan.updated = Some(today.to_owned());
                        "已清空本周刺激配额".into()
                    } else {
                        let before = profile.plan.weekly_budget.len();
                        profile.plan.weekly_budget.retain(|x| x.id != id);
                        ensure!(profile.plan.weekly_budget.len() < before, "未找到配额 {id}");
                        format!("已删除配额 {id}")
                    }
                }
                "daily" => {
                    let removed = profile
                        .daily
                        .iter()
                        .position(|x| x.date == id)
                        .map(|i| profile.daily.remove(i));
                    let Some(entry) = removed else {
                        anyhow::bail!("未找到日期 {id} 的定课记录");
                    };
                    if entry.status == "done" {
                        adjust_budget(
                            &mut profile.plan,
                            &entry.date,
                            entry.slot_used.as_deref(),
                            -1,
                        );
                    }
                    format!("已删除 {id} 的每日定课记录")
                }
                "injuries" => {
                    let before = profile.injuries.len();
                    profile.injuries.retain(|x| x.id != id);
                    ensure!(profile.injuries.len() < before, "未找到伤病条目 {id}");
                    format!("已删除伤病条目 {id}")
                }
                "benchmarks" => {
                    let before = profile.benchmarks.len();
                    profile.benchmarks.retain(|x| x.id != id);
                    ensure!(profile.benchmarks.len() < before, "未找到测试条目 {id}");
                    format!("已删除测试基准 {id}")
                }
                "logs" => {
                    let before = profile.logs.len();
                    profile.logs.retain(|x| x.id != id);
                    ensure!(profile.logs.len() < before, "未找到日志条目 {id}");
                    format!("已删除教练日志 {id}")
                }
                _ => anyhow::bail!("不支持删除 {section}"),
            }
        }
        _ => anyhow::bail!("未知 action: {action}"),
    };
    profile.updated = Some(chrono::Utc::now().to_rfc3339());
    Ok(json!({
        "saved": "profile",
        "action": action,
        "summary": summary,
        "profile": brief(profile)
    }))
}

pub async fn status(State(s): State<Shared>) -> Json<Profile> {
    Json(load(&s.svc.root))
}

pub async fn update(State(s): State<Shared>, Json(args): Json<Value>) -> Result<Json<Value>, Code> {
    let _permit = s.busy.try_acquire().map_err(|_| Code::TOO_MANY_REQUESTS)?;
    let root = s.svc.root.clone();
    let today = chrono::Local::now().date_naive().to_string();
    tokio::task::spawn_blocking(move || {
        let mut profile = load(&root);
        let receipt = apply(&mut profile, &args, &today).map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
        save(&root, &profile).map_err(|_| Code::INSUFFICIENT_STORAGE)?;
        Ok(Json(json!({"receipt": receipt, "profile": profile})))
    })
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_lifecycle_validates_persists_and_tracks_weekly_budget() {
        let root = std::env::temp_dir().join(service::random());
        std::fs::create_dir_all(&root).unwrap();
        let mut p = load(&root);
        assert!(is_empty(&p));
        assert_eq!(brief(&p)["status"], "未建档");

        let batch = apply(
            &mut p,
            &json!({
                "action": "save",
                "athlete": {
                    "heightCm": 175,
                    "weightKg": 68.5,
                    "maxHr": 193,
                    "equipment": ["跑步机", "哑铃"],
                    "weeklyDays": 4,
                    "sessionMinutes": 45
                },
                "plan": {
                    "primaryGoal": "10K 提速",
                    "phase": "基础有氧期 第 1/4 周",
                    "weeklyVolumeTarget": "16–20 km",
                    "weeklyBudget": [
                        {"category": "有氧基础", "targetCount": 2, "prescription": "40 min Z2 + 4x20s 大步跑", "flexNote": "出差限时改 25 min"},
                        {"category": "质量刺激", "targetCount": 1, "prescription": "3x6 min Z4 阈值巡航", "flexNote": "黄灯改渐加速"},
                        {"category": "力量防伤", "targetCount": 2, "prescription": "单腿+提踵+核心 30 min"}
                    ],
                    "rules": ["两条质量课间隔≥48h"]
                },
                "injury": {"site": "右膝外侧", "level": "黄灯", "painScore": 3, "restrictions": "平路低强度"},
                "benchmark": {"category": "有氧", "metric": "5K 计时", "value": "26:30"}
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(batch["saved"], "profile");
        assert_eq!(p.plan.weekly_budget.len(), 3);
        assert_eq!(p.plan.week_start.as_deref(), Some("2026-12-21"));

        // Daily adaptive proposal -> confirmed -> done increments matching weekly budget slot once
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "黄灯",
                    "context": "睡眠 6.1h、HRV 回弹 42、今晚出差前仅有 35 分钟",
                    "slotUsed": "有氧基础",
                    "session": "35 分钟 Z2 跑步机有氧 + 4×20s 大步跑",
                    "status": "confirmed"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 0);

        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "黄灯",
                    "context": "睡眠 6.1h、HRV 回弹 42",
                    "slotUsed": "有氧基础",
                    "session": "35 分钟 Z2 跑步机有氧 + 4×20s 大步跑",
                    "status": "done",
                    "feedback": "后半程心率稳在 150，腿感轻松"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 1);

        // Updating an already-done day does NOT double-count
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "黄灯",
                    "context": "睡眠 6.1h、HRV 回弹 42",
                    "slotUsed": "有氧基础",
                    "session": "35 分钟 Z2 跑步机有氧 + 4×20s 大步跑",
                    "status": "done",
                    "feedback": "补充：膝盖无不适"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 1);

        // Switching slot on a done day moves count from old slot to new slot
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "黄灯",
                    "context": "改计入质量刺激",
                    "slotUsed": "质量刺激",
                    "session": "渐加速跑",
                    "status": "done"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 0);
        assert_eq!(p.plan.weekly_budget[1].done_count, 1);

        // Downgrading done -> skipped decrements count
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "黄灯",
                    "context": "临时取消",
                    "slotUsed": "质量刺激",
                    "session": "顺延休息",
                    "status": "skipped"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[1].done_count, 0);

        // Deleting a done entry in current week decrements count, but deleting a prior-week entry does not
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "绿灯",
                    "context": "完成力量",
                    "slotUsed": "力量防伤",
                    "session": "单腿力量 30 分钟",
                    "status": "done"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[2].done_count, 1);
        apply(
            &mut p,
            &json!({"action": "delete_item", "delete": {"section": "daily", "id": "2026-12-24"}}),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[2].done_count, 0);

        // Reset week clears done_count and protects against deleting prior-week done entries
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-24",
                    "readiness": "绿灯",
                    "context": "上周完成",
                    "slotUsed": "有氧基础",
                    "session": "有氧跑",
                    "status": "done"
                }
            }),
            "2026-12-24",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 1);
        apply(&mut p, &json!({"action": "reset_week", "weekStart": "2026-12-28"}), "2026-12-28").unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 0);
        assert_eq!(p.plan.week_start.as_deref(), Some("2026-12-28"));
        apply(
            &mut p,
            &json!({
                "action": "log_daily",
                "daily": {
                    "date": "2026-12-28",
                    "readiness": "绿灯",
                    "context": "本周完成",
                    "slotUsed": "有氧基础",
                    "session": "有氧跑",
                    "status": "done"
                }
            }),
            "2026-12-28",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 1);
        apply(
            &mut p,
            &json!({"action": "delete_item", "delete": {"section": "daily", "id": "2026-12-24"}}),
            "2026-12-28",
        )
        .unwrap();
        assert_eq!(p.plan.weekly_budget[0].done_count, 1);

        save(&root, &p).unwrap();
        assert_eq!(load(&root), p);
        std::fs::remove_dir_all(root).unwrap();
    }
}
