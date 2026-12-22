//! Remember only the retry deadline. No credential or provider response is written.
use chrono::{DateTime, Utc};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
};

fn delay(header: &str, now: i64) -> i64 {
    let value = header.trim();
    let seconds = value.parse::<u32>().ok().map(i64::from).or_else(|| {
        DateTime::parse_from_rfc2822(value)
            .ok()
            .map(|date| date.timestamp().saturating_sub(now))
    });
    seconds.unwrap_or(300).max(300)
}
fn path(name: &str) -> Option<PathBuf> {
    let mut id = DefaultHasher::new();
    name.to_ascii_lowercase().hash(&mut id);
    Some(
        crate::local::data()?
            .join("Orbit/retry")
            .join(format!("{:016x}", id.finish())),
    )
}
pub fn remaining(name: &str) -> u64 {
    path(name)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|v| v.parse::<i64>().ok())
        .map(|until| until.saturating_sub(Utc::now().timestamp()).max(0) as u64)
        .unwrap_or(0)
}
#[cfg(windows)]
pub fn record(name: &str, header: &str) {
    if let Some(file) = path(name)
        && let Some(parent) = file.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let now = Utc::now().timestamp();
        let _ = fs::write(file, (now + delay(header, now)).to_string());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_delay_accepts_seconds_and_http_dates() {
        assert_eq!(delay(" 960 ", 0), 960);
        assert_eq!(delay("Thu, 01 Jan 1970 00:10:00 GMT", 0), 600);
        for s in ["", "no", "0", "-3", "1"] {
            assert_eq!(delay(s, 0), 300);
        }
    }
    #[test]
    fn account_deadlines_do_not_contain_emails() {
        assert_ne!(
            path("Claude first@example.com"),
            path("Claude second@example.com")
        );
        assert_eq!(path("Claude A@example.com"), path("Claude a@example.com"));
        assert_eq!(remaining("invalid test profile"), 0);
    }
}
