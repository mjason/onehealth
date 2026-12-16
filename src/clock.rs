use chrono::{DateTime, FixedOffset, Utc};

pub fn local(now: DateTime<Utc>, minutes: Option<i32>) -> DateTime<FixedOffset> {
    let offset = minutes
        .filter(|m| (-720..=840).contains(m))
        .and_then(|m| FixedOffset::east_opt(m * 60))
        .unwrap_or_else(|| *now.with_timezone(&chrono::Local).offset());
    now.with_timezone(&offset)
}

pub fn stamp(time: DateTime<FixedOffset>) -> String {
    time.format("%Y-%m-%d %H:%M %:z").to_string()
}

// Earlier transcripts include seconds. Normalize only the prompt, leaving stored data alone.
pub fn minute(raw: &str) -> String {
    DateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S %:z")
        .map(stamp)
        .unwrap_or_else(|_| raw.to_owned())
}

pub struct Zone(pub i32);
impl boa_engine::context::HostHooks for Zone {
    fn local_timezone_offset_seconds(&self, _unix_time_seconds: i64) -> i32 {
        self.0
    }
}

#[test]
fn calendar_queries() {
    let now = "2026-12-31T16:01:59Z".parse().unwrap();
    let here = local(now, Some(480));
    assert_eq!(stamp(here), "2027-01-01 00:01 +08:00");
    assert_eq!(minute("2027-01-01 00:01:59 +08:00"), stamp(here));
    assert_eq!(stamp(local(now, Some(-300))), "2026-12-31 11:01 -05:00");
}
