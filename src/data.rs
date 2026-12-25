#[cfg(any(windows, test))]
use chrono::DateTime;
use chrono::Utc;
#[cfg(any(windows, test))]
use serde_json::Value;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub left: u8,
    pub reset: Option<i64>,
    pub minutes: Option<u64>,
}
pub type Limits = [Option<Limit>; 2];
pub type Reading = Result<Limits, &'static str>;

#[cfg(any(windows, test))]
pub fn window(v: &Value) -> Option<Limit> {
    let used = v["usedPercent"]
        .as_f64()
        .or_else(|| v["used_percent"].as_f64())?;
    if !(0.0..=100.0).contains(&used) {
        return None;
    }
    let reset = v["resetsAt"].as_i64().or_else(|| {
        DateTime::parse_from_rfc3339(v["resets_at"].as_str()?)
            .ok()
            .map(|d| d.timestamp())
    });
    let minutes = v["windowDurationMins"]
        .as_u64()
        .or_else(|| v["window_minutes"].as_u64());
    Some(Limit {
        left: (100. - used).round() as u8,
        reset,
        minutes,
    })
}
pub fn demo(i: usize) -> Limits {
    let now = Utc::now().timestamp();
    let make = |left, m, secs| {
        Some(Limit {
            left,
            minutes: Some(m),
            reset: Some(now + secs),
        })
    };
    [
        make(
            [84, 59, 16, 93, 38, 71][i],
            300,
            [8040, 4200, 1680, 14340, 6600, 9720][i],
        ),
        make([68, 46, 28, 75, 62, 89][i], 10080, (i as i64 + 1) * 76920),
    ]
}
