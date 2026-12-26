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
    linked().0
}
pub fn linked() -> (Vec<String>, Vec<bool>) {
    labels(&crate::accounts::load_profiles().unwrap_or_default())
}
/// Names of the linked accounts and which of them are read through WSL or SSH.
pub fn labels(profiles: &[Value]) -> (Vec<String>, Vec<bool>) {
    profiles
        .iter()
        .map(|p| {
            let name = format!(
                "{} {}",
                p["provider"].as_str().unwrap_or_default(),
                p["email"].as_str().unwrap_or_default()
            );
            (name, p.get("remote").is_some())
        })
        .unzip()
}
pub type Update = (usize, Reading, Option<String>);
/// Results carry the position in `profiles`, so the caller passes the list its rows follow.
pub fn refresh_native(tx: mpsc::Sender<Update>, profiles: &[Value], due: Option<Vec<bool>>) {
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
