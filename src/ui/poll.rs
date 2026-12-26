//! One clock per linked identity. Event-driven local telemetry suppresses HTTP
//! polling while coding, and boundary-aware reconciliation probes once when a
//! known reset timestamp passes so idle users still get instant replenishment.
use std::time::{Duration, Instant};

const SLOW_SECS: u64 = 300;

/// Claude rate limits quota checks; the others can start a CLI that takes 100 MB or more.
pub(super) fn slow(name: &str) -> bool {
    [
        "Claude ",
        "Antigravity ",
        "Grok Build ",
        "GitHub Copilot ",
        "Amp ",
        "Muse Code ",
    ]
    .iter()
    .any(|p| name.starts_with(p))
}

#[derive(Clone, Copy, Default)]
pub(super) struct Poll {
    pub checked: Option<Instant>,
    pub live_at: Option<Instant>,
    pub next_reset: Option<i64>,
    delay: u64,
    throttled: bool,
    pub samples: [i64; 2],
    pub expired: bool,
}

impl Poll {
    #[cfg(any(windows, test))]
    pub fn respect_server(&mut self, seconds: u64) {
        // Anthropic sometimes sends Retry-After: 0 on 429; enforce a safe floor.
        self.delay = seconds.max(3600);
    }
    pub fn track_reset(&mut self, limits: crate::data::Limits) {
        self.next_reset = limits.iter().flatten().filter_map(|l| l.reset).min();
    }
    pub fn due(&self, now: Instant, epoch_now: i64, interval: u64, slow: bool) -> bool {
        if self.throttled {
            return self.checked.is_none_or(|last| {
                now.saturating_duration_since(last) >= Duration::from_secs(self.delay)
            });
        }
        // Reset boundary crossed (+15s server jitter buffer): reconcile once even if idle.
        if self.next_reset.is_some_and(|r| epoch_now >= r + 15) {
            return self
                .checked
                .is_none_or(|last| now.saturating_duration_since(last) >= Duration::from_secs(60));
        }
        // Fresh local telemetry (hook or JSONL tail) suppresses HTTP polling completely.
        if self
            .live_at
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(1200))
        {
            return false;
        }
        let wait = if slow {
            interval.max(SLOW_SECS)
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
            None => {
                self.samples = [chrono::Utc::now().timestamp(); 2];
                0
            }
            Some("Rate limited") => (self.delay * 2).clamp(3600, 7200),
            Some(_) => (self.delay * 2).clamp(60, 300),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remaining_server_time_wins_over_the_normal_interval() {
        let start = Instant::now();
        let mut poll = Poll::default();
        for seconds in [3600, 7200] {
            poll.finish(start, Some("Rate limited"));
            poll.respect_server(seconds);
            assert!(!poll.due(start + Duration::from_secs(seconds - 1), 0, 30, true));
            assert!(poll.due(start + Duration::from_secs(seconds), 0, 300, true));
        }
        // Retry-After: 0 must never trigger an immediate retry storm.
        poll.finish(start, Some("Rate limited"));
        poll.respect_server(0);
        assert!(!poll.due(start + Duration::from_secs(60), 0, 30, true));
    }
    #[test]
    fn live_telemetry_suppresses_http_until_reset_boundary_passes() {
        let now = Instant::now();
        let mut poll = Poll::default();
        poll.finish(now, None);
        poll.live_at = Some(now);
        poll.next_reset = Some(10_000);
        // While coding before reset: 0 HTTP calls.
        assert!(!poll.due(now + Duration::from_secs(600), 9_900, 30, true));
        assert!(!poll.due(now + Duration::from_secs(600), 10_010, 30, true));
        // 15s after reset boundary: triggers 1 targeted reconciliation probe.
        assert!(poll.due(now + Duration::from_secs(600), 10_015, 30, true));
    }
    #[test]
    fn expiration_respects_cooldown_and_throttling_is_local() {
        let now = Instant::now();
        let mut first = Poll::default();
        assert!(first.due(now, 0, 300, false));
        first.finish(now, None);
        let mut second = first;
        first.finish(now, Some("Rate limited"));
        second.expired = true;
        let after = |seconds| now + Duration::from_secs(seconds);
        assert!(!second.due(after(29), 0, 300, false));
        assert!(second.due(after(30), 0, 300, false));
        assert!(!second.due(after(30), 0, 30, true));
        assert!(second.due(after(300), 0, 30, true));
        assert!(!first.due(after(3599), 0, 30, false));
        assert!(first.due(after(3600), 0, 30, false));
    }
}
