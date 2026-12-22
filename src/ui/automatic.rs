//! Automatic navigation has one pending deadline. Changing the intent always
//! invalidates the old deadline, including when input arrives on the last frame.
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Dock,
    Collapse,
    Expand,
}
#[derive(Clone, Copy, Debug)]
pub enum View {
    Manager { focused: bool },
    Widget,
    Pill,
}
#[derive(Default)]
pub struct Automatic {
    pending: Option<(Action, Duration, Duration)>,
    seen_focus: bool,
    wait_for_exit: bool,
}

impl Automatic {
    pub fn manual_collapse(&mut self) {
        self.pending = None;
        self.wait_for_exit = true;
    }

    pub fn reset(&mut self) {
        self.pending = None;
        self.seen_focus = false;
        self.wait_for_exit = false;
    }

    pub fn remaining(&self, now: Duration) -> Option<Duration> {
        self.pending.map(|(_, _, end)| end.saturating_sub(now))
    }

    pub fn step(
        &mut self,
        now: Duration,
        view: View,
        inside: bool,
        blocked: bool,
    ) -> Option<Action> {
        if !inside {
            self.wait_for_exit = false;
        }
        if matches!(view, View::Manager { focused: true }) {
            self.seen_focus = true;
        }
        let intent = match view {
            _ if blocked => None,
            View::Manager { focused: false } if self.seen_focus => Some((Action::Dock, 180)),
            View::Manager { .. } if !inside => Some((Action::Dock, 30_000)),
            View::Widget if !inside => Some((Action::Collapse, 2_000)),
            View::Pill if inside && !self.wait_for_exit => Some((Action::Expand, 400)),
            _ => None,
        };
        let Some((action, ms)) = intent else {
            self.pending = None;
            return None;
        };
        let delay = Duration::from_millis(ms);
        match self.pending {
            Some((old, interval, end)) if old == action && interval == delay => {
                if now >= end {
                    self.pending = None;
                    return Some(action);
                }
            }
            _ => self.pending = Some((action, delay, now + delay)),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, View::*, *};
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    const ACTIVE: View = Manager { focused: true };
    const AWAY: View = Manager { focused: false };

    #[test]
    fn focus_bounce_and_initial_background_launch() {
        let mut a = Automatic::default();
        assert_eq!(a.step(ms(0), AWAY, false, false), None);
        assert_eq!(a.remaining(ms(0)), Some(ms(30000)));
        a.step(ms(100), ACTIVE, true, false);
        a.step(ms(500), AWAY, true, false);
        assert_eq!(a.step(ms(680), ACTIVE, true, false), None);
        a.step(ms(1800), AWAY, false, false);
        assert_eq!(a.step(ms(1979), AWAY, false, false), None);
        assert_eq!(a.step(ms(1980), AWAY, false, false), Some(Dock));
    }

    #[test]
    fn editor_and_activity_invalidate_due_action() {
        let mut a = Automatic::default();
        a.step(ms(0), ACTIVE, false, false);
        assert_eq!(a.step(ms(30000), AWAY, false, true), None);
        assert_eq!(a.remaining(ms(30000)), None);
        a.step(ms(90000), ACTIVE, false, false);
        assert_eq!(a.step(ms(119999), ACTIVE, false, false), None);
        assert_eq!(a.step(ms(120000), ACTIVE, false, false), Some(Dock));
    }

    #[test]
    fn hover_and_exit_have_separate_deadlines() {
        let mut a = Automatic::default();
        a.step(ms(0), Widget, false, false);
        a.step(ms(1999), Widget, true, false);
        assert_eq!(a.step(ms(4000), Widget, false, false), None);
        assert_eq!(a.step(ms(6000), Widget, false, false), Some(Collapse));
        a.step(ms(6100), Pill, true, false);
        assert_eq!(a.step(ms(6200), Pill, false, false), None);
        a.step(ms(7200), Pill, true, false);
        assert_eq!(a.step(ms(7310), Pill, true, false), None);
        assert_eq!(a.step(ms(7600), Pill, true, false), Some(Expand));
    }

    #[test]
    fn manual_close_wins_until_pointer_leaves() {
        let mut a = Automatic::default();
        a.manual_collapse();
        for n in [0, 250, 3000] {
            assert_eq!(a.step(ms(n), Pill, true, false), None);
        }
        a.step(ms(4000), Pill, false, false);
        a.step(ms(4100), Pill, true, false);
        assert_eq!(a.step(ms(4500), Pill, true, false), Some(Expand));
        a.step(ms(5000), Widget, false, false);
        a.reset();
        assert_eq!(a.step(ms(9000), Widget, false, false), None);
    }
}
