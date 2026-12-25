//! Read-only adapter for local usage series. Never opens account credentials.
use crate::data::{Limit, Reading};
use serde_json::Value;
use std::{fs, path::PathBuf, time::SystemTime};

pub struct Cache {
    source: PathBuf,
    keys: Vec<String>,
    stamp: Option<SystemTime>,
    pub updated: Vec<[i64; 2]>,
}

impl Cache {
    pub fn load() -> Option<Self> {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        let mapping = root.join("Orbit/cache-slots.json");
        let (mapping, source) = if mapping.exists() {
            (mapping, root.join("Orbit/usage-readings.json"))
        } else {
            // Older installations may still have an external read-only cache.
            (
                root.join("QuotaIsland/orca.json"),
                PathBuf::from(std::env::var_os("APPDATA")?).join("orca/orca-usage-readings.json"),
            )
        };
        let keys: Vec<String> = serde_json::from_slice(&fs::read(mapping).ok()?).ok()?;
        #[cfg(windows)]
        let keys = {
            let profiles = crate::accounts::load_profiles()?;
            (0..profiles.len())
                .map(|i| {
                    if profiles[i]["skip_cache"] == true || profiles[i]["email"].as_str().is_none()
                    {
                        String::new()
                    } else {
                        keys.get(profiles[i]["cache_index"].as_u64().unwrap_or(i as u64) as usize)
                            .cloned()
                            .unwrap_or_default()
                    }
                })
                .collect::<Vec<_>>()
        };

        Some(Self {
            source,
            updated: vec![[0; 2]; keys.len()],
            keys,
            stamp: None,
        })
    }
    #[cfg(windows)]
    pub fn invalidate(&mut self) {
        self.stamp = None;
    }
    pub fn changed(&self) -> bool {
        self.stamp != fs::metadata(&self.source).and_then(|m| m.modified()).ok()
    }
    pub fn read(&mut self, now: i64) -> Vec<Reading> {
        self.updated.fill([0; 2]);
        self.stamp = fs::metadata(&self.source).and_then(|m| m.modified()).ok();
        let Some(raw) = fs::read(&self.source)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            self.stamp = None;
            return vec![Err("Cache unavailable"); self.keys.len()];
        };
        if raw["version"] != 1 {
            return vec![Err("Unknown format"); self.keys.len()];
        }
        (0..self.keys.len())
            .map(|i| {
                if self.keys[i].is_empty() {
                    return Err("No local cache");
                }
                let (pair, latest) = read_series(&raw["series"], &self.keys[i], now);
                self.updated[i] = latest;
                pair
            })
            .collect()
    }
}
fn read_series(series: &Value, key: &str, now: i64) -> (Reading, [i64; 2]) {
    let mut latest = [0; 2];
    let names = if key.starts_with("local|antigravity|") {
        ["gemini-5h", "gemini-weekly"]
    } else {
        ["session", "weekly"]
    };
    let pair = [0, 1].map(|k| {
        let lane = names[k];
        let value = &series[format!("{key}|{lane}")];
        let point = value["points"].as_array()?.last()?;
        let timestamp = point[0].as_i64()?;
        let used = point[1].as_u64().filter(|v| *v <= 100)?;
        let reset = point[2].as_i64();

        let minutes = value["windowMinutes"].as_u64()?;
        if timestamp > now
            || reset.is_some_and(|s| s <= now)
            || (reset.is_none()
                && now.saturating_sub(timestamp) >= minutes.saturating_mul(60) as i64)
        {
            return None;
        }
        latest[k] = timestamp;
        Some(Limit {
            left: 100 - used as u8,
            reset,
            minutes: Some(minutes),
        })
    });
    (
        if pair.iter().all(Option::is_none) {
            Err("Awaiting Orca")
        } else {
            Ok(pair)
        },
        latest,
    )
}

#[test]
fn expires_old_samples_and_separates_accounts() {
    let series = serde_json::json!({"local|codex|a|weekly":{"windowMinutes":10080,"points":[[101,50,112],[102,76,112]]},"local|codex|b|weekly":{"windowMinutes":10080,"points":[[101,4,124]]}});
    let (reading, time) = read_series(&series, "local|codex|a", 105);
    assert_eq!(time, [0, 102]);
    assert_eq!(reading.unwrap()[1].unwrap().left, 24);
    assert!(read_series(&series, "local|codex|a", 112).0.is_err());
}

/// A fresh session measurement must never replace a newer weekly reading.
pub fn merge(
    row: &mut Reading,
    seen: &mut [i64; 2],
    sample: Reading,
    times: [i64; 2],
    now: i64,
) -> bool {
    let Ok(pair) = sample else { return false };
    let mut changed = false;
    for k in 0..2 {
        if pair[k].is_some()
            && times[k] > seen[k]
            && (0..=86400).contains(&now.saturating_sub(times[k]))
        {
            let mut current = row.unwrap_or_default();
            current[k] = pair[k];
            *row = Ok(current);
            seen[k] = times[k];
            changed = true;
        }
    }
    changed
}

#[test]
fn only_newer_unexpired_windows_replace_previous_values() {
    let mut seen = [100, 100];
    let mut row = Ok(crate::data::demo(0));
    let sample = Ok(crate::data::demo(1));
    assert!(merge(&mut row, &mut seen, sample, [101, 98], 102));
    assert_eq!(seen, [101, 100]);
    assert_eq!(row.unwrap().map(|q| q.unwrap().left), [59, 68]);
    assert!(!merge(&mut row, &mut seen, sample, [102, 103], 102000));
    assert!(!merge(&mut row, &mut seen, sample, [105, 103], 102));
}
