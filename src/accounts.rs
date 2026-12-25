//! Linked-account storage: DPAPI on Windows, a 0600 JSON file elsewhere.
//! A store that exists but cannot be read is never overwritten.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, &'static str>;

pub const UNREADABLE: &str = "Account file unreadable. Nothing was changed.";

pub fn store_path() -> Option<PathBuf> {
    // Windows keeps the folder name of earlier releases so their links survive the update.
    let (dir, file) = if cfg!(windows) {
        ("QuotaIsland", "profiles.dpapi")
    } else {
        ("Orbit", "profiles.json")
    };
    Some(crate::local::data()?.join(dir).join(file))
}

/// Only the legacy DPAPI format implied a provider from the array position.
/// Records this version does not understand are kept as they are.
pub fn normalize(records: Vec<Value>) -> Option<Vec<Value>> {
    let legacy = records.len() == 6 && records.iter().all(|r| r.get("provider").is_none());
    let mut result = Vec::with_capacity(records.len());
    for (index, mut item) in records.into_iter().enumerate() {
        if legacy {
            if item["email"].as_str().is_none_or(str::is_empty) {
                continue;
            }
            item["provider"] = json!(match index {
                4 => "Claude",
                5 => "Antigravity",
                _ => "Codex",
            });
            item["cache_index"] = json!(index);
        }
        if !item["provider"].is_string() || !item["email"].is_string() {
            return None;
        }
        result.push(item);
    }
    Some(result)
}

fn decode(bytes: &mut [u8]) -> Option<Vec<Value>> {
    #[cfg(windows)]
    let parsed = crate::native::decrypt(bytes);
    #[cfg(not(windows))]
    let parsed = serde_json::from_slice(bytes).ok();
    parsed.and_then(normalize)
}

fn load_from(path: &Path) -> Result<Vec<Value>> {
    match fs::read(path) {
        Ok(mut bytes) => decode(&mut bytes).ok_or(UNREADABLE),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(UNREADABLE),
    }
}

pub fn load() -> Result<Vec<Value>> {
    load_from(&store_path().ok_or("Local storage unavailable.")?)
}

/// Tokens written by earlier versions are dropped: provider CLIs own them.
fn strip_tokens(all: &[Value]) -> Vec<Value> {
    let mut all = all.to_vec();
    for item in &mut all {
        if let Some(obj) = item.as_object_mut() {
            for key in ["access", "refresh", "expires_at"] {
                obj.remove(key);
            }
        }
    }
    all
}

fn save_to(path: &Path, all: &[Value]) -> Result<()> {
    let err = "Unable to save account profiles.";
    // Refuse to replace a store that cannot be read back.
    load_from(path)?;
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("Refusing to write to a symlinked profiles file.");
    }
    fs::create_dir_all(path.parent().ok_or(err)?).map_err(|_| err)?;
    let all = strip_tokens(all);
    #[cfg(windows)]
    let bytes = crate::native::encrypt(&all)?;
    #[cfg(not(windows))]
    let bytes = serde_json::to_vec(&all).map_err(|_| err)?;
    let tmp = path.with_extension("new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    std::io::Write::write_all(&mut options.open(&tmp).map_err(|_| err)?, &bytes)
        .map_err(|_| err)?;
    if path.exists() {
        fs::copy(path, path.with_extension("bak")).map_err(|_| err)?;
    }
    fs::rename(tmp, path).map_err(|_| err)
}

/// Read, change and write under one lock.
fn update(change: impl FnOnce(&mut Vec<Value>) -> Result<()>) -> Result<()> {
    let path = store_path().ok_or("Local storage unavailable.")?;
    fs::create_dir_all(path.parent().ok_or(UNREADABLE)?)
        .map_err(|_| "Unable to save account profiles.")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))
        .map_err(|_| "Accounts busy. Try again.")?;
    lock.try_lock().map_err(|_| "Accounts busy. Try again.")?;
    let mut all = load_from(&path)?;
    change(&mut all)?;
    save_to(&path, &all)
}

fn same_identity(a: &Value, b: &Value) -> bool {
    a["provider"] == b["provider"]
        && a["account"] == b["account"]
        && a["email"]
            .as_str()
            .zip(b["email"].as_str())
            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn validate(all: &[Value], slot: usize, candidate: &Value) -> Result<()> {
    candidate["email"]
        .as_str()
        .filter(|s| s.contains('@') && !s.contains(char::is_whitespace))
        .ok_or("Enter an account email.")?;
    if all
        .iter()
        .enumerate()
        .any(|(i, p)| i != slot && same_identity(p, candidate))
    {
        return Err("This account is already linked.");
    }
    Ok(())
}

fn place(all: &mut Vec<Value>, slot: usize, mut candidate: Value) -> Result<()> {
    if slot > all.len() {
        return Err("Profiles changed. Restart Orbit.");
    }
    validate(all, slot, &candidate)?;
    if let Some(old) = all.get_mut(slot) {
        candidate["cache_index"] = old["cache_index"].clone();
        candidate["skip_cache"] = old["skip_cache"].clone();
        *old = candidate;
    } else {
        candidate["skip_cache"] = json!(true);
        all.push(candidate);
    }
    Ok(())
}

/// Save a reviewed account at `slot` (the list length adds one).
pub fn save(slot: usize, candidate: Value) -> Result<()> {
    update(|all| place(all, slot, candidate))
}

/// Remove the link. The CLI stays signed in.
pub fn unlink(slot: usize) -> Result<()> {
    update(|all| {
        if slot >= all.len() {
            return Err("Profiles changed. Restart Orbit.");
        }
        all.remove(slot);
        Ok(())
    })
}

pub fn load_profiles() -> Option<Vec<Value>> {
    load().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(provider: &str, email: &str, account: &str) -> Value {
        json!({"provider":provider,"email":email,"account":account})
    }

    #[test]
    fn same_email_in_two_workspaces_links_twice_but_not_the_same_one() {
        let mut all = vec![record("Codex", "a@b", "personal")];
        place(&mut all, 1, record("Codex", "a@b", "team")).unwrap();
        assert_eq!(all.len(), 2);
        assert!(place(&mut all, 2, record("Codex", "A@B", "team")).is_err());
        // Re-linking a slot with its own identity is allowed.
        place(&mut all, 0, record("Codex", "a@b", "personal")).unwrap();
        assert!(place(&mut all, 9, record("Codex", "c@d", "x")).is_err());
        assert!(place(&mut all, 2, record("Codex", "no email", "x")).is_err());
    }

    #[test]
    fn unreadable_store_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("orbit-store-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profiles.json");
        assert!(load_from(&path).unwrap().is_empty());
        fs::write(&path, b"not accounts").unwrap();
        assert_eq!(load_from(&path), Err(UNREADABLE));
        assert_eq!(
            save_to(&path, &[record("Codex", "a@b", "1")]),
            Err(UNREADABLE)
        );
        assert_eq!(fs::read(&path).unwrap(), b"not accounts");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(not(windows))]
    #[test]
    fn saving_keeps_unknown_records_drops_tokens_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("orbit-keep-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profiles.json");
        let future =
            json!({"provider":"Future","email":"a@b","extra":1,"refresh":"secret","remote":{}});
        save_to(&path, std::slice::from_ref(&future)).unwrap();
        let saved = load_from(&path).unwrap();
        assert_eq!(saved[0]["extra"], 1);
        assert!(saved[0].get("remote").is_some());
        assert!(saved[0].get("refresh").is_none());
        save_to(&path, &saved).unwrap();
        assert!(path.with_extension("bak").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_and_dynamic() {
        let mut old = vec![json!({}); 6];
        old[5] = json!({"email":"a@b"});
        let migrated = normalize(old).unwrap();
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0]["provider"], "Antigravity");
        assert_eq!(migrated[0]["cache_index"], 5);
        assert!(normalize(vec![]).unwrap().is_empty());
        assert!(normalize(vec![json!({"email":"a@b"})]).is_none());
    }
}
