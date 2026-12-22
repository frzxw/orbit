//! Optional user-supplied payment feed. Never infer a payment from quota.
use super::*;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Receipt {
    provider: String,
    email: String,
    plan: String,
    currency: String,
    cents: u64,
    status: String,
    paid_on: NaiveDate,
    period_start: NaiveDate,
    period_end: NaiveDate,
}

impl Receipt {
    fn matches(&self, s: &Subscription, today: NaiveDate) -> bool {
        self.status == "paid"
            && self.paid_on <= today
            && self.paid_on <= self.period_end
            && self.period_start <= today
            && today < self.period_end
            && s.status == Status::Active
            && s.cents == Some(self.cents)
            && self.cents > 0
            && s.currency == self.currency
            && s.provider.eq_ignore_ascii_case(&self.provider)
            && s.email.eq_ignore_ascii_case(&self.email)
            && !self.plan.is_empty()
            && self.plan.eq_ignore_ascii_case(&s.plan)
            && s.started.is_none_or(|day| day <= self.period_start)
            && (s.started == Some(self.period_start)
                || s.renewal(self.period_start) == Some(self.period_start))
            && self.period_start.succ_opt().and_then(|d| s.renewal(d)) == Some(self.period_end)
    }
}

#[derive(Default)]
pub struct Receipts {
    checked: Option<Instant>,
    rows: Vec<Receipt>,
}

impl Receipts {
    pub fn refresh(&mut self) -> bool {
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        {
            return false;
        }
        self.checked = Some(Instant::now());
        self.rows = crate::local::data()
            .and_then(|dir| {
                let file = dir.join("Orbit/payments.json");
                let meta = std::fs::symlink_metadata(&file).ok()?;
                if !meta.is_file() || meta.len() > 2_000_000 {
                    return None;
                }
                serde_json::from_slice(&std::fs::read(file).ok()?).ok()
            })
            .unwrap_or_default();
        true
    }
    pub fn paid_until(&self, s: &Subscription, today: NaiveDate) -> Option<NaiveDate> {
        self.rows
            .iter()
            .find(|r| r.matches(s, today))
            .map(|r| r.period_end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipt_requires_account_amount_and_exact_period() {
        let mut s = Subscription {
            provider: "Claude".into(),
            email: "alex@example.com".into(),
            plan: "Pro".into(),
            started: date("2026-01-31").unwrap(),
            cents: Some(2000),
            ..Default::default()
        };
        let mut row:Receipt=serde_json::from_str(r#"{"provider":"Claude","email":"alex@example.com","plan":"Pro","currency":"USD","cents":2000,"status":"paid","paid_on":"2026-02-28","period_start":"2026-02-28","period_end":"2026-03-31"}"#).unwrap();
        assert!(row.matches(&s, row.period_start));
        assert!(!row.matches(&s, row.period_end));
        row.status = "refunded".into();
        assert!(!row.matches(&s, row.period_start));
        row.status = "paid".into();
        s.email = "other@example.com".into();
        assert!(!row.matches(&s, row.period_start));
        s.email = row.email.clone();
        s.cents = Some(1999);
        assert!(!row.matches(&s, row.period_start));
    }
}
