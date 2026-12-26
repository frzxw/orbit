//! Local quota telemetry (live hook snapshots and Codex session JSONL tailing)
//! plus burn-rate, ETA, waste-risk, and best-headroom calculations.
use crate::data::{Limit, Limits, Reading};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub provider: String,
    pub email: Option<String>,
    pub reading: Option<Limits>,
    pub updated_at: i64,
    #[allow(dead_code)]
    pub source: &'static str,
}

#[derive(Default)]
pub struct Telemetry {
    codex_file: Option<PathBuf>,
    codex_offset: u64,
    codex_last: Option<Snapshot>,
    live_stamps: std::collections::HashMap<PathBuf, SystemTime>,
    live_last: std::collections::HashMap<PathBuf, Snapshot>,
    history: Vec<Vec<(i64, u8)>>,
}

impl Telemetry {
    pub fn live_dir() -> Option<PathBuf> {
        crate::local::data().map(|d| d.join("Orbit/live"))
    }

    /// Read all live snapshots in `Orbit/live/*.json` (written by hooks or `orbit-cli report`).
    pub fn poll_live(&mut self, now: i64) -> Vec<Snapshot> {
        let Some(dir) = Self::live_dir() else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > 65_536 {
                continue;
            }
            let stamp = meta.modified().ok();
            if stamp.is_some()
                && self.live_stamps.get(&path).copied() == stamp
                && let Some(cached) = self.live_last.get(&path)
            {
                out.push(cached.clone());
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(val) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let fallback_provider = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Claude");
            if let Some(snap) = parse_live_snapshot(&val, fallback_provider, now) {
                if let Some(s) = stamp {
                    self.live_stamps.insert(path.clone(), s);
                }
                self.live_last.insert(path, snap.clone());
                out.push(snap);
            }
        }
        out
    }

    /// Tail the newest Codex session JSONL from the last read byte offset.
    pub fn poll_codex(&mut self, now: i64) -> Option<Snapshot> {
        let dir = codex_sessions_dir()?;
        let newest = newest_jsonl(&dir)?;
        if self.codex_file.as_ref() != Some(&newest) {
            self.codex_file = Some(newest.clone());
            self.codex_offset = 0;
        }
        if let Some(snap) = tail_codex_jsonl(&newest, &mut self.codex_offset, now) {
            self.codex_last = Some(snap);
        }
        self.codex_last.clone()
    }

    /// `from` gives the earlier slot of each account.
    #[allow(dead_code)]
    pub fn remap(&mut self, from: &[Option<usize>]) {
        self.history = from
            .iter()
            .map(|j| {
                j.and_then(|j| self.history.get(j).cloned())
                    .unwrap_or_default()
            })
            .collect();
    }

    /// Record a confirmed remaining-percent reading for burn-rate & ETA computation.
    pub fn record(&mut self, slot: usize, now: i64, limits: Limits) {
        if self.history.len() <= slot {
            self.history.resize_with(slot + 1, Vec::new);
        }
        let Some(left) = limits[0].map(|l| l.left) else {
            return;
        };
        let samples = &mut self.history[slot];
        if let Some(&(ts, prev)) = samples.last() {
            // Reset ring buffer when a window replenishes (remaining jumps up).
            if left > prev.saturating_add(5) {
                samples.clear();
            } else if now <= ts || (left == prev && now - ts < 60) {
                return;
            }
        }
        samples.push((now, left));
        if samples.len() > 16 {
            samples.remove(0);
        }
    }

    /// Estimated burn rate in percent-per-hour for the 5h window.
    pub fn burn_per_hour(&self, slot: usize) -> Option<f32> {
        let samples = self.history.get(slot)?;
        if samples.len() < 2 {
            return None;
        }
        let (t0, l0) = *samples.first()?;
        let (t1, l1) = *samples.last()?;
        let dt = (t1 - t0) as f32;
        if dt < 30. || l0 <= l1 {
            return None;
        }
        let rate = (l0 - l1) as f32 / (dt / 3600.);
        (rate >= 0.5).then_some(rate)
    }

    /// Estimated minutes until 5h quota reaches 0% at current pace.
    pub fn eta_minutes(&self, slot: usize, remaining: u8) -> Option<u64> {
        if remaining == 0 {
            return Some(0);
        }
        let rate = self.burn_per_hour(slot)?;
        let mins = ((remaining as f32 / rate) * 60.).round() as u64;
        (mins <= 600).then_some(mins)
    }
}

/// Effective usable quota percentage bounded by the tightest active window.
pub fn effective_left(limits: Limits) -> Option<u8> {
    limits.iter().flatten().map(|l| l.left).min()
}

/// True when a 5h window resets within 45 minutes while >=35% effective quota is unused.
/// Never fires when the weekly window is already exhausted or below 35%.
pub fn waste_risk(limits: Limits, now: i64) -> Option<(u8, i64)> {
    let primary = limits[0]?;
    let reset = primary.reset?;
    let usable = effective_left(limits)?;
    let secs_left = reset - now;
    if usable >= 35 && (60..=2700).contains(&secs_left) {
        Some((usable, secs_left / 60))
    } else {
        None
    }
}

/// Pick the account index with the highest effective usable headroom right now.
/// Accounts with any exhausted window (e.g. weekly 0% even if 5h is 100%) are excluded.
pub fn best_account(rows: &[Reading]) -> Option<usize> {
    rows.iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let pair = *row.as_ref().ok()?;
            let effective = effective_left(pair)?;
            if effective == 0 {
                return None;
            }
            let secondary = pair
                .iter()
                .flatten()
                .map(|l| l.left)
                .max()
                .unwrap_or(effective);
            Some((i, (effective, secondary)))
        })
        .max_by_key(|&(_, score)| score)
        .map(|(i, _)| i)
}

pub fn parse_live_snapshot(val: &Value, fallback_provider: &str, now: i64) -> Option<Snapshot> {
    let provider = val["provider"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_provider);
    let provider = crate::catalog::canonical(provider).to_string();
    let email = val["email"]
        .as_str()
        .map(str::trim)
        .filter(|s| s.contains('@'))
        .map(str::to_owned);
    let rl = val.get("rate_limits").unwrap_or(val);
    let updated_at = val["updated_at"].as_i64().unwrap_or(now);
    let pair = [0, 1].map(|k| {
        let key = ["five_hour", "seven_day"][k];
        let alt = ["primary", "secondary"][k];
        let minutes = [300u64, 10080][k];
        let item = rl.get(key).or_else(|| rl.get(alt))?;
        let used = item
            .get("used_percentage")
            .or_else(|| item.get("used_percent"))
            .or_else(|| item.get("utilization"))?
            .as_f64()?;
        if !(0.0..=100.0).contains(&used) {
            return None;
        }
        let reset = item.get("resets_at").and_then(|v| {
            v.as_i64().or_else(|| {
                v.as_str()
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.timestamp())
            })
        });
        if reset.is_some_and(|r| r <= now) {
            return None;
        }
        Some(Limit {
            left: (100. - used).round().clamp(0., 100.) as u8,
            reset,
            minutes: item
                .get("window_minutes")
                .and_then(Value::as_u64)
                .or(Some(minutes)),
        })
    });
    if pair.iter().all(Option::is_none) {
        return None;
    }
    Some(Snapshot {
        provider,
        email,
        reading: Some(pair),
        updated_at,
        source: "Live hook",
    })
}

pub fn parse_codex_rate_limits(rl: &Value, now: i64) -> Option<Limits> {
    let pair = [0, 1].map(|k| {
        let key = ["primary", "secondary"][k];
        let default_mins = [300u64, 10080][k];
        let item = rl.get(key)?;
        let used = item.get("used_percent")?.as_f64()?;
        if !(0.0..=100.0).contains(&used) {
            return None;
        }
        let reset = item.get("resets_at").and_then(Value::as_i64);
        if reset.is_some_and(|r| r <= now) {
            return None;
        }
        let minutes = item
            .get("window_minutes")
            .and_then(Value::as_u64)
            .unwrap_or(default_mins);
        Some(Limit {
            left: (100. - used).round().clamp(0., 100.) as u8,
            reset,
            minutes: Some(minutes),
        })
    });
    if pair.iter().all(Option::is_none) {
        None
    } else {
        Some(pair)
    }
}

fn tail_codex_jsonl(path: &Path, offset: &mut u64, now: i64) -> Option<Snapshot> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < *offset {
        *offset = 0;
    }
    if len == *offset {
        return None;
    }
    file.seek(SeekFrom::Start(*offset)).ok()?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut latest = None;
    let mut budget: usize = 2 * 1024 * 1024;
    while budget > 0 {
        let Ok(n) = reader.read_line(&mut line) else {
            break;
        };
        if n == 0 {
            break;
        }
        *offset += n as u64;
        budget = budget.saturating_sub(n);
        if line.len() <= 256 * 1024
            && line.contains("\"rate_limits\"")
            && let Ok(val) = serde_json::from_str::<Value>(&line)
            && let Some(rl) = val
                .pointer("/payload/rate_limits")
                .or_else(|| val.get("rate_limits"))
            && let Some(limits) = parse_codex_rate_limits(rl, now)
        {
            latest = Some(Snapshot {
                provider: "Codex".into(),
                email: None,
                reading: Some(limits),
                updated_at: now,
                source: "Live session",
            });
        }
        line.clear();
    }
    latest
}

fn codex_sessions_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    let dir = home.join(".codex/sessions");
    dir.is_dir().then_some(dir)
}

fn newest_jsonl(root: &Path) -> Option<PathBuf> {
    // Walk year/month/day subdirectories picking the lexicographically newest folder first.
    let mut cur = root.to_path_buf();
    for _ in 0..3 {
        let mut dirs: Vec<_> = fs::read_dir(&cur)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if dirs.is_empty() {
            break;
        }
        dirs.sort();
        cur = dirs.pop()?;
    }
    fs::read_dir(&cur)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jsonl"))
        .max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// Safely configure Claude Code's `statusLine` to pipe turn telemetry to `orbit-cli hook claude`.
/// Preserves any existing statusLine command by wrapping it with `--wrap`.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn install_claude_hook(settings_path: &Path, cli_exe: &str) -> Result<(), &'static str> {
    if cli_exe.is_empty() || cli_exe.contains(['\r', '\n', '\0', '"']) {
        return Err("Invalid CLI executable path.");
    }
    if fs::symlink_metadata(settings_path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("Refusing to overwrite a symlinked settings.json.");
    }
    let mut doc: Value = match fs::read(settings_path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| "Invalid Claude settings.json.")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(_) => return Err("Cannot read Claude settings.json."),
    };
    let obj = doc.as_object_mut().ok_or("Invalid Claude settings.json.")?;
    let existing = obj
        .get("statusLine")
        .and_then(|s| s.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains("orbit-cli"));
    let command = if let Some(prev) = existing {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        let encoded = URL_SAFE_NO_PAD.encode(prev.as_bytes());
        format!("\"{cli_exe}\" hook claude --wrap-b64 {encoded}")
    } else {
        format!("\"{cli_exe}\" hook claude")
    };
    obj.insert(
        "statusLine".into(),
        json!({"type": "command", "command": command}),
    );
    if let Some(parent) = settings_path.parent() {
        fs::create_dir_all(parent).map_err(|_| "Cannot create .claude directory.")?;
    }
    let tmp = settings_path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|_| "Cannot serialize settings.")?;
    fs::write(&tmp, bytes).map_err(|_| "Cannot write Claude settings.json.")?;
    fs::rename(&tmp, settings_path).map_err(|_| "Cannot update Claude settings.json.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_hook_and_codex_jsonl_tail() {
        let now = 1_800_000_000;
        let hook = json!({
            "rate_limits": {
                "five_hour": {"used_percentage": 24.4, "resets_at": now + 3600},
                "seven_day": {"used_percentage": 60.0, "resets_at": now + 86400}
            }
        });
        let snap = parse_live_snapshot(&hook, "Claude", now).unwrap();
        let pair = snap.reading.unwrap();
        assert_eq!(pair[0].unwrap().left, 76);
        assert_eq!(pair[1].unwrap().left, 40);

        let dir = std::env::temp_dir().join(format!("orbit-tel-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rollout.jsonl");
        let line1 = json!({"payload":{"rate_limits":{"primary":{"used_percent":25.0,"window_minutes":300,"resets_at":now+1000},"secondary":{"used_percent":50.0,"window_minutes":10080,"resets_at":now+9000}}}});
        fs::write(&path, format!("{line1}\n")).unwrap();
        let mut offset = 0;
        let first = tail_codex_jsonl(&path, &mut offset, now).unwrap();
        assert_eq!(first.reading.unwrap()[0].unwrap().left, 75);
        assert!(tail_codex_jsonl(&path, &mut offset, now).is_none());
        let line2 = json!({"payload":{"rate_limits":{"primary":{"used_percent":40.0,"window_minutes":300,"resets_at":now+1000}}}});
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        use std::io::Write;
        writeln!(f, "{line2}").unwrap();
        let second = tail_codex_jsonl(&path, &mut offset, now).unwrap();
        assert_eq!(second.reading.unwrap()[0].unwrap().left, 60);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn burn_rate_eta_waste_and_best_account() {
        let mut t = Telemetry::default();
        let lim = |left, reset| {
            [
                Some(Limit {
                    left,
                    reset: Some(reset),
                    minutes: Some(300),
                }),
                Some(Limit {
                    left: 80,
                    reset: Some(reset + 86400),
                    minutes: Some(10080),
                }),
            ]
        };
        t.record(0, 1000, lim(90, 5000));
        t.record(0, 2800, lim(60, 5000)); // 30% in 0.5h = 60%/hr
        let rate = t.burn_per_hour(0).unwrap();
        assert!((rate - 60.0).abs() < 0.5);
        assert_eq!(t.eta_minutes(0, 60), Some(60));
        assert_eq!(waste_risk(lim(50, 2800 + 1800), 2800), Some((50, 30)));
        assert_eq!(waste_risk(lim(20, 2800 + 1800), 2800), None);
        let rows = vec![
            Ok([
                Some(Limit {
                    left: 100,
                    reset: Some(5000),
                    minutes: Some(300),
                }),
                Some(Limit {
                    left: 0,
                    reset: Some(90000),
                    minutes: Some(10080),
                }),
            ]),
            Ok(lim(15, 5000)),
            Ok(lim(85, 5000)),
            Err("Rate limited"),
        ];
        // Account 0 has 5h=100% but weekly=0%, so it is excluded and account 2 wins.
        assert_eq!(best_account(&rows), Some(2));
        assert_eq!(waste_risk(rows[0].unwrap(), 3200), None);
    }

    #[test]
    fn install_claude_hook_wraps_existing_command() {
        let dir = std::env::temp_dir().join(format!("orbit-hook-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(
            &path,
            r#"{"statusLine":{"type":"command","command":"my-bar"}}"#,
        )
        .unwrap();
        install_claude_hook(&path, "orbit-cli").unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let cmd = saved["statusLine"]["command"].as_str().unwrap();
        assert!(cmd.contains("orbit-cli") && cmd.contains("--wrap-b64"));
        let _ = fs::remove_dir_all(&dir);
    }
}
