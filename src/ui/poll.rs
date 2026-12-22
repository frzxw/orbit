//! One clock per linked identity. A rate limit on one account never blocks another.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default)]
pub(super) struct Poll {
    pub checked: Option<Instant>,
    delay: u64,
    throttled: bool,
    pub expired: bool,
}

impl Poll {
    #[cfg(windows)]
    pub fn respect_server(&mut self, seconds: u64) {
        self.delay = self.delay.max(seconds);
    }
    pub fn due(&self, now: Instant, interval: u64, claude: bool) -> bool {
        let wait = if claude {
            300
        } else if self.expired {
            30
        } else {
            interval
        };
        self.checked.is_none_or(|last| {
            now.saturating_duration_since(last) >= Duration::from_secs(wait.max(self.delay))
        })
    }
    pub fn retry_in(&self) -> Option<u64> {
        self.checked
            .filter(|_| self.throttled)
            .map(|t| self.delay.saturating_sub(t.elapsed().as_secs()))
    }
    pub fn finish(&mut self, now: Instant, error: Option<&str>) {
        self.checked = Some(now);
        self.expired = false;
        self.throttled = error == Some("Rate limited");
        self.delay = match error {
            None => 0,
            Some("Rate limited") => (self.delay * 2).clamp(300, 1800),
            Some(_) => (self.delay * 2).clamp(60, 300),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiration_respects_cooldown_and_throttling_is_local() {
        let now = Instant::now();
        let mut first = Poll::default();
        assert!(first.due(now, 300, false));
        first.finish(now, None);
        let mut second = first;
        first.finish(now, Some("Rate limited"));
        second.expired = true;
        let after = |seconds| now + Duration::from_secs(seconds);
        assert!(!second.due(after(29), 300, false));
        assert!(second.due(after(30), 300, false));
        assert!(!second.due(after(30), 30, true));
        assert!(second.due(after(300), 30, true));
        assert!(!first.due(after(299), 30, false));
        assert!(first.due(after(300), 30, false));
        first.finish(after(300), Some("Rate limited"));
        assert!(!first.due(after(899), 30, false));
        first.finish(after(900), None);
        assert!(first.due(after(930), 30, false));
    }
}
