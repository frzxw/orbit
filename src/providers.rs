use crate::data::Reading;
use serde_json::Value;
use std::{sync::mpsc, thread};

pub fn names(demo: bool) -> Vec<String> {
    if demo {
        return [
            "Codex alex@work.example",
            "Codex sam@work.example",
            "Codex alex@home.example",
            "Codex dev@studio.example",
            "Claude alex@home.example",
            "Antigravity sam@work.example",
        ]
        .into_iter()
        .map(String::from)
        .collect();
    }
    crate::accounts::load_profiles()
        .unwrap_or_default()
        .iter()
        .map(|p| {
            format!(
                "{} {}",
                p["provider"].as_str().unwrap_or_default(),
                p["email"].as_str().unwrap_or_default()
            )
        })
        .collect()
}
/// Which accounts are read through WSL or SSH, in the order of `names`.
pub fn hosted(demo: bool) -> Vec<bool> {
    if demo {
        return vec![false; names(true).len()];
    }
    crate::accounts::load_profiles()
        .unwrap_or_default()
        .iter()
        .map(|p| p.get("remote").is_some())
        .collect()
}
pub type Update = (usize, Reading, Option<String>);
pub fn refresh_native(
    tx: mpsc::Sender<Update>,
    expected: Option<Vec<String>>,
    due: Option<Vec<bool>>,
) {
    let profiles = crate::accounts::load_profiles().unwrap_or_default();
    if let Some(names) = expected
        && (profiles.len() != names.len()
            || profiles.iter().zip(&names).any(|(p, n)| {
                n.rsplit_once(' ').is_none_or(|(provider, email)| {
                    p["provider"] != provider || p["email"] != email
                })
            }))
    {
        for i in 0..names.len() {
            let _ = tx.send((i, Err("Accounts changed. Restart Orbit."), None));
        }
        return;
    }
    // Limit concurrent HTTP requests and CLI processes, even for large workspaces.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let count = due
        .as_ref()
        .map_or(profiles.len(), |v| v.iter().filter(|x| **x).count());
    thread::scope(|scope| {
        for _ in 0..count.min(3) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(profile) = profiles.get(i) else {
                        break;
                    };
                    if due.as_ref().is_some_and(|mask| mask.get(i) != Some(&true)) {
                        continue;
                    }
                    if tx.send(probe(i, profile)).is_err() {
                        break;
                    }
                }
            });
        }
    });
}

pub fn probe(i: usize, profile: &Value) -> Update {
    if profile["email"].as_str().is_none_or(str::is_empty) {
        return (i, Err("Not linked"), None);
    }
    match crate::link::usage(profile) {
        Ok((limits, plan)) => (i, Ok(limits), plan),
        Err(error) => (i, Err(error), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn demo_labels() {
        let labels = names(true);
        assert!(labels[5].starts_with("Antigravity "));
        assert!(labels.iter().all(|s| s.contains('@') && !s.contains('·')));
    }
}
