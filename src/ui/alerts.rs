//! Compare only provider-confirmed readings. Expired display data is not proof
//! that a limit reset, and failures must not erase the previous baseline.
use crate::data::Limits;
use std::collections::HashMap;

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub struct Notification {
    pub title: &'static str,
    pub body: String,
    pub provider: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub provider: String,
    pub days_left: i64,
    pub trial: bool,
}
impl Notification {
    #[cfg(windows)]
    pub fn test() -> Self {
        Self {
            title: "Test notification",
            body: "Orbit desktop notifications are working.".into(),
            provider: None,
        }
    }
}
#[derive(Default)]
pub struct Alerts {
    last: HashMap<String, Limits>,
    pending: Vec<Notification>,
    issues: std::collections::HashSet<String>,
    waste_notified: HashMap<String, i64>,
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    history: Option<std::path::PathBuf>,
    renewal_pending: bool,
    last_renewal: Option<chrono::NaiveDate>,
}
impl Alerts {
    pub fn new(persist: bool) -> Self {
        let history = if persist {
            crate::local::data().map(|p| p.join("Orbit/last-renewal-notification"))
        } else {
            None
        };
        let last_renewal = history
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok()?.parse().ok());
        Self {
            history,
            last_renewal,
            ..Self::default()
        }
    }
    pub fn connection(&mut self, name: &str, account: usize, error: Option<&str>, enabled: bool) {
        if error.is_none() {
            self.issues.remove(name);
        }
        if enabled
            && matches!(
                error,
                Some(
                    "Sign in required"
                        | "Sign in to agy"
                        | "Account changed"
                        | "Check agy login"
                        | "Check CLI login"
                )
            )
            && self.issues.insert(name.to_string())
        {
            let provider = crate::catalog::provider_of(name);
            let title = if super::locale::id() {
                "Periksa sesi masuk"
            } else {
                "Check your sign-in"
            };
            self.pending.push(Notification {
                title,
                body: format!(
                    "{provider} #{} · {}",
                    account + 1,
                    if super::locale::id() {
                        "Buka Orbit untuk memeriksa akun."
                    } else {
                        "Open Orbit to review this account."
                    }
                ),
                provider: Some(provider.to_string()),
            });
        }
    }
    pub fn observe(
        &mut self,
        name: &str,
        account: usize,
        current: Limits,
        now: i64,
        mode: u8,
        threshold: u8,
    ) {
        let previous = self.last.entry(name.to_owned()).or_default();
        for (index, (before, after)) in previous.iter_mut().zip(current).enumerate() {
            let Some(new) = after else { continue };
            let Some(old) = before.replace(new) else {
                continue;
            };
            if old.minutes != new.minutes {
                continue;
            }
            let reset = new.left > old.left
                && (old.left == 0
                    || old
                        .reset
                        .is_some_and(|end| end <= now && new.reset.is_some_and(|next| next > end)));
            let title = if mode <= 1 && reset {
                "Quota replenished"
            } else if matches!(mode, 0 | 2) && old.left > 0 && new.left == 0 {
                "Quota limit reached"
            } else if old.left > threshold && new.left > 0 && new.left <= threshold {
                "Low quota"
            } else {
                continue;
            };
            let provider = crate::catalog::provider_of(name);
            let window = super::period(new.minutes, index);
            let period = super::locale::tr(&window);
            let left = if super::locale::id() {
                format!("Sisa {}%", new.left)
            } else {
                format!("{}% remaining", new.left)
            };
            self.pending.push(Notification {
                title,
                body: format!("{provider} #{}  ·  {period}  ·  {left}", account + 1),
                provider: Some(provider.to_string()),
            });
        }
    }
    pub fn waste(&mut self, name: &str, account: usize, left: u8, mins: i64, reset_at: i64) {
        // Some providers report seconds left, so the same reset moves a little on every check.
        if self
            .waste_notified
            .get(name)
            .is_some_and(|last| last.abs_diff(reset_at) < 300)
        {
            return;
        }
        self.waste_notified.insert(name.to_owned(), reset_at);
        let provider = crate::catalog::provider_of(name);
        let body = if super::locale::id() {
            format!(
                "{provider} #{} · Sisa {left}% akan reset dalam {mins} mnt",
                account + 1
            )
        } else {
            format!(
                "{provider} #{} · {left}% unused resets in {mins}m",
                account + 1
            )
        };
        self.pending.push(Notification {
            title: "Unused quota",
            body,
            provider: Some(provider.to_string()),
        });
    }
    pub fn reminders(&mut self, today: chrono::NaiveDate, due: &[Reminder]) {
        if due.is_empty() || self.last_renewal == Some(today) {
            return;
        }
        self.last_renewal = Some(today);
        self.renewal_pending = true;
        for item in due {
            let provider = crate::catalog::canonical(&item.provider);
            let title = if item.trial {
                "Trial ending"
            } else {
                "Renewal reminder"
            };
            let body = match (super::locale::id(), item.trial, item.days_left) {
                (true, true, 0) => format!("{provider} · Masa trial berakhir hari ini."),
                (true, true, d) => format!("{provider} · Masa trial berakhir dalam {d} hari."),
                (true, false, 0) => format!("{provider} · Diperpanjang hari ini."),
                (true, false, d) => format!("{provider} · Diperpanjang dalam {d} hari."),
                (false, true, 0) => format!("{provider} · Trial ends today."),
                (false, true, 1) => format!("{provider} · Trial ends in 1 day."),
                (false, true, d) => format!("{provider} · Trial ends in {d} days."),
                (false, false, 0) => format!("{provider} · Renews today."),
                (false, false, 1) => format!("{provider} · Renews in 1 day."),
                (false, false, d) => format!("{provider} · Renews in {d} days."),
            };
            self.pending.push(Notification {
                title,
                body,
                provider: Some(provider.to_string()),
            });
        }
    }
    #[cfg(any(windows, test))]
    pub fn accepted(&mut self) {
        if std::mem::take(&mut self.renewal_pending)
            && let Some(date) = self.last_renewal
            && let Some(path) = &self.history
            && let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_ok()
        {
            let _ = std::fs::write(path, date.to_string());
        }
    }
    #[cfg(windows)]
    pub fn retry(&mut self, message: Notification) {
        self.pending.push(message);
    }
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
    #[cfg(any(windows, test))]
    pub fn take(&mut self) -> Option<Notification> {
        if self.pending.is_empty() {
            return None;
        }
        if self.pending.len() == 1 {
            return self.pending.pop();
        }
        let same_provider = self.pending[0].provider.as_deref().filter(|p| {
            self.pending
                .iter()
                .all(|n| n.provider.as_deref() == Some(*p))
        });
        if same_provider.is_none() && self.pending.len() <= 3 {
            return Some(self.pending.remove(0));
        }
        let provider = same_provider.map(str::to_owned);
        let events = std::mem::take(&mut self.pending);
        let mut body = events
            .iter()
            .map(|n| format!("{} · {}", super::locale::tr(n.title), n.body))
            .collect::<Vec<_>>()
            .join("\n");
        if body.encode_utf16().count() > 255 {
            let total = events.len();
            body = if super::locale::id() {
                format!("{total} pembaruan. Buka Orbit untuk melihat detailnya.")
            } else {
                format!("{total} updates. Open Orbit for details.")
            };
        }
        Some(Notification {
            title: "Account updates",
            body,
            provider,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Limit;
    #[test]
    fn one_unused_quota_alert_per_window_when_the_reset_time_drifts() {
        let mut alerts = Alerts::default();
        for reset in [10_000, 10_001, 9_998, 28_000] {
            alerts.waste("Factory a@b", 0, 80, 30, reset);
        }
        assert_eq!(alerts.pending.len(), 2);
    }
    #[test]
    fn remember_only_accepted_reminders() {
        let path = std::env::temp_dir().join(format!("orbit-reminder-{}", std::process::id()));
        let mut alerts = Alerts {
            history: Some(path.clone()),
            ..Default::default()
        };
        let today = chrono::Local::now().date_naive();
        let due = [Reminder {
            provider: "Claude".into(),
            days_left: 0,
            trial: true,
        }];
        alerts.reminders(today, &due);
        let notice = alerts.take().unwrap();
        assert_eq!(notice.provider.as_deref(), Some("Claude"));
        assert_eq!(notice.title, "Trial ending");
        assert!(!path.exists());
        alerts.accepted();
        let mut restarted = Alerts {
            last_renewal: std::fs::read_to_string(&path).unwrap().parse().ok(),
            ..Default::default()
        };
        std::fs::remove_file(path).unwrap();
        restarted.reminders(today, &due);
        assert!(!restarted.has_pending());
        restarted.reminders(today.succ_opt().unwrap(), &due);
        assert!(restarted.has_pending());
    }
    #[test]
    fn concurrent_events_keep_period_and_hide_identity() {
        let mut a = Alerts::default();
        let values = |left, weekly| {
            [
                Some(Limit {
                    minutes: Some(300),
                    reset: None,
                    left,
                }),
                Some(Limit {
                    minutes: Some(10080),
                    reset: None,
                    left: weekly,
                }),
            ]
        };
        for current in [values(0, 40), values(98, 0)] {
            a.observe("Codex alex@example.com", 1, current, 0, 0, 20);
        }
        let notice = a.take().unwrap();
        assert!(notice.body.contains("5h") && notice.body.contains("98%"));
        assert!(notice.body.contains("Weekly") && notice.body.contains("0%"));
        assert!(!notice.body.contains('@'));
        for i in 0..40 {
            a.connection(&format!("Claude {i}"), i, Some("Sign in required"), true);
        }
        let digest = a.take().unwrap();
        assert!(digest.body.contains("40") && digest.body.encode_utf16().count() <= 255);
    }
    #[test]
    fn threshold_and_session_notifications_rearm() {
        let mut a = Alerts::default();
        let name = "Codex test@example.org";
        for left in [60, 21, 20, 16, 10] {
            a.observe(
                name,
                0,
                [
                    Some(Limit {
                        left,
                        minutes: Some(300),
                        reset: None,
                    }),
                    None,
                ],
                0,
                3,
                20,
            );
        }
        assert_eq!(a.take().unwrap().body.lines().count(), 1);
        for _ in 0..3 {
            a.connection(name, 0, Some("Sign in required"), true);
        }
        assert_eq!(a.take().unwrap().body.lines().count(), 1);
        a.connection(name, 0, None, true);
        a.connection(name, 0, Some("Sign in required"), true);
        assert!(a.take().is_some());
        a.accepted();
    }
    #[test]
    fn only_confirmed_changes_notify_once() {
        let mut a = Alerts::default();
        let read = |left, reset| {
            [
                Some(Limit {
                    left,
                    reset: Some(reset),
                    minutes: Some(300),
                }),
                None,
            ]
        };
        let name = "Claude alex@example.com";
        a.observe(name, 0, read(5, 10), 0, 0, 0);
        a.observe(name, 0, read(6, 10), 1, 0, 0);
        a.observe(name, 0, [None, None], 10, 0, 0);
        assert!(a.take().is_none());
        a.observe(name, 0, read(100, 20), 11, 0, 0);
        assert!(!a.take().unwrap().body.contains('@'));
        a.observe(name, 0, read(100, 20), 12, 0, 0);
        assert!(a.take().is_none());
        a.observe(name, 0, read(0, 20), 15, 0, 0);
        assert!(a.take().is_some());
        a.observe(name, 0, read(0, 20), 16, 0, 0);
        assert!(a.take().is_none());
        let day = chrono::NaiveDate::default();
        let due = [
            Reminder {
                provider: "Claude".into(),
                days_left: 1,
                trial: false,
            },
            Reminder {
                provider: "ChatGPT".into(),
                days_left: 0,
                trial: true,
            },
        ];
        a.reminders(day, &due);
        let first = a.take().unwrap();
        let second = a.take().unwrap();
        assert_eq!(first.provider.as_deref(), Some("Claude"));
        assert_eq!(second.provider.as_deref(), Some("ChatGPT"));
        a.reminders(day, &due);
        assert!(a.take().is_none());
    }
}
