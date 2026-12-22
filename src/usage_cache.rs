//! Read-only adapter for local usage series. Never opens account credentials.
use crate::data::{Limit, Reading};
use serde_json::Value;
use std::{fs, path::PathBuf, time::SystemTime};

pub struct Cache {
    source: PathBuf,
    keys: [String; 6],
    stamp: Option<SystemTime>,
    pub updated: [Option<i64>; 6],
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
        let keys: [String; 6] = serde_json::from_slice(&fs::read(mapping).ok()?).ok()?;
        #[cfg(windows)]
        let keys = {
            let profiles = crate::native::profiles()?;
            std::array::from_fn(|i| {
                if profiles[i]["skip_cache"] == true || profiles[i]["email"].as_str().is_none() {
                    String::new()
                } else {
                    keys[i].clone()
                }
            })
        };

        Some(Self {
            source,
            keys,
            stamp: None,
            updated: [None; 6],
        })
    }
    pub fn changed(&self) -> bool {
        self.stamp != fs::metadata(&self.source).and_then(|m| m.modified()).ok()
    }
    pub fn read(&mut self, now: i64) -> [Reading; 6] {
        self.stamp = fs::metadata(&self.source).and_then(|m| m.modified()).ok();
        let Some(raw) = fs::read(&self.source)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            self.stamp = None;
            return [Err("Cache unavailable"); 6];
        };
        if raw["version"] != 1 {
            return [Err("Unknown format"); 6];
        }
        std::array::from_fn(|i| {
            if self.keys[i].is_empty() {
                return Err("No local cache");
            }
            let (pair, latest) = read_series(&raw["series"], &self.keys[i], now);
            self.updated[i] = latest;
            pair
        })
    }
}
fn read_series(series: &Value, key: &str, now: i64) -> (Reading, Option<i64>) {
    let mut latest = None;
    let names = if key.starts_with("local|antigravity|") {
        ["gemini-5h", "gemini-weekly"]
    } else {
        ["session", "weekly"]
    };
    let pair = names.map(|lane| {
        let value = &series[format!("{key}|{lane}")];
        let point = value["points"].as_array()?.last()?;
        let timestamp = point[0].as_i64()?;
        let used = point[1].as_u64().filter(|v| *v <= 100)?;
        let reset = point[2].as_i64();
        latest = latest.max(Some(timestamp));
        let minutes = value["windowMinutes"].as_u64()?;
        if reset.is_some_and(|s| s <= now)
            || (reset.is_none()
                && now.saturating_sub(timestamp) >= minutes.saturating_mul(60) as i64)
        {
            return None;
        }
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
    assert_eq!(time, Some(102));
    assert_eq!(reading.unwrap()[1].unwrap().left, 24);
    assert!(read_series(&series, "local|codex|a", 112).0.is_err());
}
