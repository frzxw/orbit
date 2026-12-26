pub(super) fn countdown(sec: i64) -> String {
    if sec <= 0 {
        return "Due".into();
    }
    if super::locale::id() {
        let m = sec.saturating_add(59) / 60;
        return if m >= 1440 {
            format!("{}h {}j", m / 1440, m % 1440 / 60)
        } else if m >= 60 {
            format!("{}j {}m", m / 60, m % 60)
        } else {
            format!("{m}m")
        };
    }
    let m = sec.saturating_add(59) / 60;
    if m >= 1440 {
        format!("{}d {}h", m / 1440, m % 1440 / 60)
    } else if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}
/// Claude reports no reset for an untouched session, because its 5 hours start with the first use.
pub(super) fn resets_in(limit: &crate::data::Limit, now: i64) -> Option<String> {
    match (limit.reset, limit.left, limit.minutes) {
        (Some(end), ..) => Some(countdown(end.saturating_sub(now))),
        (None, 100, Some(300)) => Some(countdown(300 * 60)),
        _ => None,
    }
}
pub(super) fn period(m: Option<u64>, i: usize) -> String {
    if super::locale::id()
        && let Some(v) = m
        && v != 10080
    {
        return if v % 1440 == 0 {
            format!("{}h", v / 1440)
        } else if v % 60 == 0 {
            format!("{}j", v / 60)
        } else {
            format!("{v}m")
        };
    }
    match m {
        Some(10080) => "Weekly".into(),
        Some(x) if x % 1440 == 0 => format!("{}d", x / 1440),
        Some(x) if x % 60 == 0 => format!("{}h", x / 60),
        Some(x) => format!("{x}m"),
        None => ["Primary", "Other"][i].into(),
    }
}
#[test]
fn time_labels() {
    assert_eq!(countdown(0), "Due");
    assert_eq!(countdown(3601), "1h 1m");
    assert_eq!(countdown(86400), "1d 0h");
}
#[test]
fn untouched_session_shows_its_full_length() {
    let limit = |left, reset, minutes| crate::data::Limit {
        left,
        reset,
        minutes: Some(minutes),
    };
    let shown = |l| resets_in(&l, 1_000);
    assert_eq!(shown(limit(100, None, 300)), Some(countdown(18_000)));
    assert_eq!(shown(limit(100, Some(4_600), 300)), Some(countdown(3_600)));
    // Unknown stays unknown once the session is in use, and for windows that may not roll.
    assert_eq!(shown(limit(80, None, 300)), None);
    assert_eq!(shown(limit(100, None, 43_200)), None);
}
