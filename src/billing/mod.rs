//! Local billing records. No token, password or provider response belongs here.
pub mod fx;
use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};
pub mod receipts;
mod store;
pub use store::Store;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Cycle {
    #[default]
    Monthly,
    Yearly,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Status {
    #[default]
    Active,
    Paused,
    Cancelled,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Subscription {
    #[serde(skip)]
    pub paid_until: Option<NaiveDate>,
    pub provider: String,
    pub email: String,
    pub plan: String,
    pub started: Option<NaiveDate>,
    pub anchor: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<NaiveDate>,
    pub cycle: Cycle,
    pub currency: String,
    pub cents: Option<u64>,
    pub status: Status,
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
}
impl Default for Subscription {
    fn default() -> Self {
        Self {
            paid_until: None,
            provider: String::new(),
            email: String::new(),
            plan: String::new(),
            started: None,
            anchor: None,
            ends: None,
            cycle: Cycle::Monthly,
            currency: "USD".into(),
            cents: None,
            status: Status::Active,
            notes: String::new(),
            models: Vec::new(),
        }
    }
}
impl Subscription {
    pub fn name(&self) -> String {
        format!("{} {}", self.provider, self.email)
    }
    pub fn matches(&self, name: &str) -> bool {
        name.rsplit_once(' ').is_some_and(|(provider, email)| {
            self.provider.eq_ignore_ascii_case(provider) && self.email.eq_ignore_ascii_case(email)
        })
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.provider.trim().is_empty() || self.provider.chars().count() > 48 {
            return Err("Enter a provider of up to 48 characters.");
        }
        if !self
            .email
            .split_once('@')
            .is_some_and(|(name, host)| !name.is_empty() && !host.is_empty() && !host.contains('@'))
            || self.email.contains(char::is_whitespace)
        {
            return Err("Enter a valid account email.");
        }
        if self.currency.len() != 3 || !self.currency.chars().all(|c| c.is_ascii_uppercase()) {
            return Err("Use a three-letter currency such as USD or IDR.");
        }
        if let (Some(s), Some(a)) = (self.started, self.anchor)
            && a < s
        {
            return Err("First renewal must be on or after the start date.");
        }
        if let (Some(s), Some(e)) = (self.started, self.ends)
            && e < s
        {
            return Err("End date must be on or after the start date.");
        }
        Ok(())
    }
    // Compute from the original anniversary to avoid drifting from Jan 31 to Mar 28.
    pub fn renewal(&self, today: NaiveDate) -> Option<NaiveDate> {
        if self.status != Status::Active {
            return None;
        }
        if let Some(end) = self.ends {
            return (end >= today).then_some(end);
        }
        let today = today.max(self.paid_until.unwrap_or(today));
        let origin = self.anchor.or(self.started)?;
        let step = match self.cycle {
            Cycle::Monthly => 1,
            Cycle::Yearly => 12,
        };
        let elapsed =
            (today.year() - origin.year()) * 12 + today.month() as i32 - origin.month() as i32;
        let n = (elapsed.max(0) as u32 / step).max(u32::from(self.anchor.is_none()));
        let date = origin.checked_add_months(Months::new(n * step))?;
        if date < today {
            origin.checked_add_months(Months::new((n + 1) * step))
        } else {
            Some(date)
        }
    }
    pub fn yearly(&self, today: NaiveDate) -> Option<u64> {
        if self.status != Status::Active
            || self.started.is_some_and(|s| s > today)
            || self.ends.is_some_and(|e| e < today)
        {
            return None;
        }
        self.cents?
            .checked_mul(if self.cycle == Cycle::Monthly { 12 } else { 1 })
    }
}
pub fn amount(text: &str) -> Result<Option<u64>, &'static str> {
    let s = text.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let err = "Enter a positive price or zero, with up to two decimal places.";
    if whole.is_empty()
        || whole.len() > 12
        || frac.len() > 2
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return Err(err);
    }
    Ok(Some(
        whole.parse::<u64>().map_err(|_| err)? * 100
            + format!("{frac:0<2}").parse::<u64>().map_err(|_| err)?,
    ))
}
pub fn money(cents: u128) -> String {
    let whole = (cents / 100).to_string();
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c);
    }
    if !cents.is_multiple_of(100) {
        out.push_str(&format!(".{:02}", cents % 100));
    }
    out
}
pub fn date(text: &str) -> Result<Option<NaiveDate>, &'static str> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
        .ok()
        .filter(|d| (1..=9999).contains(&d.year()))
        .map(Some)
        .ok_or("Enter a valid date in YYYY-MM-DD format.")
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn day(s: &str) -> NaiveDate {
        date(s).unwrap().unwrap()
    }
    fn item() -> Subscription {
        Subscription {
            provider: "Codex".into(),
            email: "foo@example.com".into(),
            started: Some(day("2024-01-31")),
            ..Default::default()
        }
    }
    #[test]
    fn calendar() {
        let mut s = item();
        assert_eq!(s.renewal(day("2024-02-29")), Some(day("2024-02-29")));
        assert_eq!(s.renewal(day("2024-03-01")), Some(day("2024-03-31")));
        s.cycle = Cycle::Yearly;
        s.started = Some(day("2024-02-29"));
        assert_eq!(s.renewal(day("2025-02-01")), Some(day("2025-02-28")));
        s.anchor = Some(day("2024-03-15"));
        assert_eq!(s.renewal(day("2024-03-01")), s.anchor);
        s.status = Status::Cancelled;
        assert!(s.renewal(day("2025-01-01")).is_none());
    }
    #[test]
    fn manual_trial_end_date() {
        let mut s = item();
        s.started = Some(day("2026-12-20"));
        s.ends = Some(day("2026-12-19"));
        assert!(s.validate().is_err());
        s.ends = Some(day("2026-12-27"));
        assert!(s.validate().is_ok());
        assert_eq!(s.renewal(day("2026-12-25")), Some(day("2026-12-27")));
        assert_eq!(s.renewal(day("2026-12-27")), Some(day("2026-12-27")));
        assert_eq!(s.renewal(day("2026-12-28")), None);
    }
    #[test]
    fn prices() {
        assert_eq!(amount("2.3"), Ok(Some(230)));
        assert_eq!(amount(""), Ok(None));
        assert_eq!(money(123456789), "1,234,567.89");
        for s in ["-1", "1,000", "2.333", "NaN"] {
            assert!(amount(s).is_err());
        }
        assert!(date("2025-02-29").is_err());
    }
    #[cfg(unix)]
    #[test]
    fn a_process_started_during_a_save_does_not_keep_the_lock() {
        let dir = std::env::temp_dir().join(format!("orbit-lock-{}", std::process::id()));
        let mut store = Store::load(dir.join("test.json"));
        std::thread::scope(|s| {
            let spawner = s.spawn(|| {
                for _ in 0..150 {
                    let _ = std::process::Command::new("true").status();
                }
            });
            loop {
                store.save(vec![item()]).unwrap();
                if spawner.is_finished() {
                    break;
                }
            }
        });
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn persists_and_rejects_stale_updates() {
        let dir = std::env::temp_dir().join(format!(
            "orbit-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let path = dir.join("test.json");
        let mut a = Store::load(path.clone());
        let mut b = Store::load(path.clone());
        a.save(vec![item()]).unwrap();
        assert!(b.save(vec![]).is_err());
        assert!(a.save(vec![item(), item()]).is_err());
        assert_eq!(Store::load(path.clone()).items.len(), 1);
        a.save(vec![]).unwrap();
        assert!(Store::load(path.clone()).items.is_empty());
        fs::write(&path, "broken").unwrap();
        assert!(Store::load(path).save(vec![]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
