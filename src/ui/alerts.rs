//! Compare only provider-confirmed readings. Expired display data is not proof
//! that a limit reset, and failures must not erase the previous baseline.
use crate::data::Limits;
use std::collections::HashMap;

#[derive(Default)]
pub struct Alerts {
    last: HashMap<String, Limits>,
    pending: Vec<String>,
    last_renewal: Option<chrono::NaiveDate>,
}
impl Alerts {
    pub fn observe(&mut self, name: &str, account: usize, current: Limits, now: i64) {
        let previous = self.last.entry(name.to_owned()).or_default();
        let mut reset = false;
        let mut empty = false;
        for (before, after) in previous.iter_mut().zip(current) {
            let Some(new) = after else { continue };
            if let Some(old) = before
                && old.minutes == new.minutes
            {
                reset |= new.left > old.left
                    && (old.left == 0
                        || old.reset.is_some_and(|end| {
                            end <= now && new.reset.is_some_and(|next| next > end)
                        }));
                empty |= old.left > 0 && new.left == 0;
            }
            *before = Some(new);
        }
        if !reset && !empty {
            return;
        }
        let provider = name.split_whitespace().next().unwrap_or("AI");
        let title = match (super::locale::id(), empty) {
            (true, true) => "Batas kuota tercapai",
            (true, false) => "Kuota bertambah",
            (false, true) => "Quota limit reached",
            (false, false) => "Quota replenished",
        };
        self.pending
            .push(format!("{provider} #{} · {title}", account + 1));
    }
    pub fn reminders(&mut self, today: chrono::NaiveDate, count: usize) {
        if count == 0 || self.last_renewal == Some(today) {
            return;
        }
        self.last_renewal = Some(today);
        self.pending.push(if super::locale::id() {
            format!("{count} perpanjangan hari ini atau besok.")
        } else {
            format!("Renewals today or tomorrow: {count}")
        });
    }
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
    #[cfg(any(windows, test))]
    pub fn take(&mut self) -> Option<String> {
        if self.pending.is_empty() {
            return None;
        }
        let events = std::mem::take(&mut self.pending);
        Some(events.join("\n"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Limit;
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
        a.observe(name, 0, read(5, 10), 0);
        a.observe(name, 0, read(6, 10), 1);
        a.observe(name, 0, [None, None], 10);
        assert!(a.take().is_none());
        a.observe(name, 0, read(100, 20), 11);
        assert!(!a.take().unwrap().contains('@'));
        a.observe(name, 0, read(100, 20), 12);
        assert!(a.take().is_none());
        a.observe(name, 0, read(0, 20), 15);
        assert!(a.take().is_some());
        a.observe(name, 0, read(0, 20), 16);
        assert!(a.take().is_none());
        let day = chrono::NaiveDate::default();
        a.reminders(day, 2);
        assert!(a.take().is_some());
        a.reminders(day, 2);
        assert!(a.take().is_none());
    }
}
