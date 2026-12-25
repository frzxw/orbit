//! Cross-platform account storage (DPAPI on Windows, 0600 JSON on Linux/macOS),
//! multi-account session reading, OAuth token persistence, and safe relinking.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, &'static str>;

fn home_dir() -> Result<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .ok_or("No home directory.")
}

fn codex(raw: &Value) -> Result<Value> {
    let tokens = &raw["tokens"];
    let error = "Sign in to Codex in this profile first.";
    let body = tokens["id_token"]
        .as_str()
        .and_then(|s| s.split('.').nth(1))
        .ok_or(error)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(body.trim_end_matches('='))
        .map_err(|_| error)?;
    let info: Value = serde_json::from_slice(&bytes).map_err(|_| error)?;
    let account = tokens["account_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(error)?;
    let access = tokens["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(error)?;
    Ok(json!({"email":info["email"],"account":account,"access":access}))
}

// Only the legacy DPAPI format implied a provider from the array position.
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
        if !matches!(
            item["provider"].as_str(),
            Some("Codex" | "Claude" | "Antigravity")
        ) || !item["email"].as_str()?.contains('@')
        {
            return None;
        }
        result.push(item);
    }
    Some(result)
}

fn validate(all: &[Value], slot: usize, candidate: &Value) -> Result<()> {
    let email = candidate["email"]
        .as_str()
        .filter(|s| s.contains('@') && !s.contains(char::is_whitespace))
        .ok_or("No account email in this session.")?;
    // Reject duplicates on OTHER slots while always allowing re-linking the target slot.
    if all.iter().enumerate().any(|(i, p)| {
        i != slot
            && p["provider"] == candidate["provider"]
            && p["email"]
                .as_str()
                .is_some_and(|e| e.eq_ignore_ascii_case(email))
    }) {
        return Err("This account is already linked. Choose another profile.");
    }
    Ok(())
}

pub fn load_profiles() -> Option<Vec<Value>> {
    #[cfg(windows)]
    {
        crate::native::profiles()
    }
    #[cfg(not(windows))]
    {
        let path = crate::local::data()?.join("Orbit/profiles.json");
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok().and_then(normalize)
    }
}

fn save_profiles(all: &[Value]) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let dir =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Windows storage unavailable.")?)
                .join("QuotaIsland");
        let path = dir.join("profiles.dpapi");
        let err = "Unable to save the Windows profile.";
        fs::create_dir_all(&dir).map_err(|_| err)?;
        let _lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(dir.join("profiles.dpapi.lock"))
            .map_err(|_| "Accounts busy. Try again.")?;
        let tmp = dir.join("profiles.dpapi.new");
        fs::write(&tmp, crate::native::encrypt(all)?).map_err(|_| err)?;
        fs::rename(tmp, path).map_err(|_| err)?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let dir = crate::local::data()
            .ok_or("Local storage unavailable.")?
            .join("Orbit");
        let path = dir.join("profiles.json");
        let err = "Unable to save account profiles.";
        fs::create_dir_all(&dir).map_err(|_| err)?;
        if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err("Refusing to write to a symlinked profiles file.");
        }
        let mut bytes = serde_json::to_vec(all).map_err(|_| err)?;
        let tmp = dir.join("profiles.json.tmp");
        fs::write(&tmp, &bytes).map_err(|_| err)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp, &path).map_err(|_| err)?;
        for b in &mut bytes {
            // SAFETY: volatile write clears serialized token buffer before drop.
            unsafe {
                std::ptr::write_volatile(b, 0);
            }
        }
        Ok(())
    }
}

fn read_json(path: &Path) -> Result<Value> {
    let data = fs::read(path).map_err(|_| "Session not found. Sign in first.")?;
    serde_json::from_slice(&data).map_err(|_| "Unreadable CLI session.")
}

pub fn session(provider: &str, folder: &str) -> Result<Value> {
    let home = home_dir()?;
    let named = if folder.is_empty() || folder == "default" || provider == "Codex" {
        None
    } else {
        crate::profiles::folder(
            if provider == "Claude" {
                "claude"
            } else {
                "agy"
            },
            folder,
        )?
    };
    match provider {
        "Claude" => {
            let config = read_json(&named.as_ref().unwrap_or(&home).join(".claude.json"))?;
            let auth = read_json(
                &named
                    .unwrap_or_else(|| home.join(".claude"))
                    .join(".credentials.json"),
            )?;
            let oauth = &auth["claudeAiOauth"];
            let refresh = oauth["refreshToken"].as_str().filter(|s| !s.is_empty());
            let expires_at = oauth["expiresAt"].as_i64().unwrap_or_default();
            let expired = expires_at <= chrono::Utc::now().timestamp_millis();
            if expired && refresh.is_none() {
                return Err("Sign in required");
            }
            let mut record = json!({
                "email": config["oauthAccount"]["emailAddress"],
                "access": oauth["accessToken"],
                "expires_at": expires_at,
            });
            if let Some(token) = refresh {
                record["refresh"] = json!(token);
            }
            Ok(record)
        }
        "Antigravity" => {
            let home = named.unwrap_or(home);
            let auth = read_json(&home.join(".gemini/antigravity-cli/antigravity-oauth-token"))?;
            Ok(json!({"email": auth["id_token_email"]}))
        }
        "Codex" => {
            let path = if folder.trim().is_empty() || folder.trim() == "default" {
                home.join(".codex")
            } else {
                let raw = PathBuf::from(folder.trim().trim_matches('"'));
                if raw.is_absolute() {
                    raw
                } else {
                    crate::profiles::folder("codex", folder.trim())?
                        .unwrap_or_else(|| home.join(".codex"))
                }
            };
            let mut profile = codex(&read_json(&path.join("auth.json"))?)?;
            profile["home"] = json!(path);
            Ok(profile)
        }
        _ => Err("Unsupported provider."),
    }
}

pub fn current_session(expected: &Value) -> Option<Value> {
    if expected.get("remote").is_some() {
        return None;
    }
    let provider = expected["provider"].as_str()?;
    // Direct PKCE Claude accounts store refresh tokens directly in Orbit's store without a CLI folder.
    if provider == "Claude"
        && expected["home"].as_str().is_none_or(str::is_empty)
        && expected["refresh"].as_str().is_some_and(|s| !s.is_empty())
    {
        return Some(expected.clone());
    }
    let folder = expected["home"].as_str().unwrap_or_default();
    let mut candidate = session(provider, folder).ok()?;
    candidate["provider"] = expected["provider"].clone();
    candidate["home"] = expected["home"].clone();
    (candidate["email"] == expected["email"] && candidate["account"] == expected["account"])
        .then_some(candidate)
}

/// Persist refreshed Claude OAuth tokens to both the source CLI file (when present
/// and matching) and Orbit's encrypted/0600 account store.
pub fn update_claude_tokens(
    expected: &Value,
    access: &str,
    refresh: Option<&str>,
    expires_at: i64,
) {
    let Some(email) = expected["email"].as_str() else {
        return;
    };
    if let Ok(home) = home_dir() {
        let folder = expected["home"].as_str().unwrap_or_default();
        let named = if folder.is_empty() || folder == "default" {
            Ok(None)
        } else {
            crate::profiles::folder("claude", folder)
        };
        if let Ok(named) = named {
            let config_path = named.as_ref().unwrap_or(&home).join(".claude.json");
            let creds_path = named
                .unwrap_or_else(|| home.join(".claude"))
                .join(".credentials.json");
            if let Ok(config) = read_json(&config_path)
                && config["oauthAccount"]["emailAddress"]
                    .as_str()
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
                && let Ok(mut auth) = read_json(&creds_path)
                && let Some(oauth) = auth.get_mut("claudeAiOauth").and_then(Value::as_object_mut)
            {
                oauth.insert("accessToken".into(), json!(access));
                oauth.insert("expiresAt".into(), json!(expires_at));
                if let Some(token) = refresh.filter(|s| !s.is_empty()) {
                    oauth.insert("refreshToken".into(), json!(token));
                }
                if let Ok(mut bytes) = serde_json::to_vec(&auth) {
                    let tmp = creds_path.with_extension("json.tmp");
                    let is_symlink =
                        fs::symlink_metadata(&creds_path).is_ok_and(|m| m.file_type().is_symlink());
                    if !is_symlink && fs::write(&tmp, &bytes).is_ok() {
                        let _ = fs::rename(&tmp, &creds_path);
                    }
                    for b in &mut bytes {
                        // SAFETY: volatile write clears serialized token buffer before drop.
                        unsafe {
                            std::ptr::write_volatile(b, 0);
                        }
                    }
                }
            }
        }
    }
    let Some(mut all) = load_profiles() else {
        return;
    };
    let mut updated = false;
    for item in &mut all {
        if item["provider"] == "Claude"
            && item.get("remote").is_none()
            && item["email"]
                .as_str()
                .is_some_and(|e| e.eq_ignore_ascii_case(email))
        {
            item["access"] = json!(access);
            item["expires_at"] = json!(expires_at);
            if let Some(token) = refresh.filter(|s| !s.is_empty()) {
                item["refresh"] = json!(token);
            }
            updated = true;
        }
    }
    if updated {
        let _ = save_profiles(&all);
    }
}

/// Save or replace a linked account directly from a verified session or OAuth PKCE record.
pub fn save_direct(slot: usize, mut candidate: Value) -> Result<crate::providers::Update> {
    let mut all = load_profiles().unwrap_or_default();
    if slot > all.len() {
        return Err("Profiles changed. Restart Orbit.");
    }
    if let Some(obj) = candidate.as_object_mut() {
        obj.remove("remote");
    }
    validate(&all, slot, &candidate)?;
    let result = crate::providers::probe(slot, &candidate);
    // Allow linking even if rate-limited right now, as long as credentials are valid.
    if let Err(err) = result.1
        && err != "Rate limited"
    {
        return Err(err);
    }
    if let Some(old) = all.get_mut(slot) {
        candidate["cache_index"] = old["cache_index"].clone();
        candidate["skip_cache"] = old["skip_cache"].clone();
        *old = candidate;
    } else {
        candidate["skip_cache"] = json!(true);
        all.push(candidate);
    }
    save_profiles(&all)?;
    Ok(result)
}

pub fn change(
    slot: usize,
    provider: &str,
    folder: &str,
    unlink: bool,
    reviewed: Option<(String, Option<String>)>,
) -> Result<crate::providers::Update> {
    let mut all = load_profiles().unwrap_or_default();
    if slot > all.len() || (unlink && slot >= all.len()) {
        return Err("Profiles changed. Restart Orbit.");
    }
    if unlink {
        all.remove(slot);
        save_profiles(&all)?;
        return Ok((slot, Err("Not linked"), None));
    }
    let mut candidate = session(provider, folder)?;
    if let Some((email, workspace)) = reviewed
        && (!candidate["email"]
            .as_str()
            .is_some_and(|e| e.eq_ignore_ascii_case(&email))
            || (workspace.is_some() && candidate["account"].as_str() != workspace.as_deref()))
    {
        return Err("Session changed. Check the account again.");
    }
    candidate["provider"] = json!(provider);
    if provider != "Codex" {
        candidate["home"] = json!(folder);
    }
    save_direct(slot, candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_keeps_only_usage_fields() {
        let body = URL_SAFE_NO_PAD.encode(br#"{"email":"alex@example.org"}"#);
        let session = json!({"tokens":{"id_token":format!("a.{body}.b"),"account_id":"one","access_token":"sample","refresh_token":"private"}});
        let profile = codex(&session).unwrap();
        assert_eq!(
            profile,
            json!({"access":"sample","email":"alex@example.org","account":"one"})
        );
        assert!(codex(&json!({})).is_err());
    }
    #[test]
    fn relink_allows_replacing_invalid_slot_while_blocking_other_duplicates() {
        let all = vec![
            json!({"provider":"Claude","email":"old@b","remote":{"target":"wsl"}}),
            json!({"provider":"Claude","email":"other@b"}),
        ];
        // Re-linking slot 0 with a new or same email succeeds.
        assert!(validate(&all, 0, &json!({"provider":"Claude","email":"old@b"})).is_ok());
        assert!(validate(&all, 0, &json!({"provider":"Claude","email":"new@b"})).is_ok());
        // Cannot duplicate slot 1's email onto slot 0.
        assert!(validate(&all, 0, &json!({"provider":"Claude","email":"other@b"})).is_err());
        // Multi-account: adding a 3rd Claude email succeeds.
        assert!(validate(&all, 2, &json!({"provider":"Claude","email":"third@b"})).is_ok());
    }
    #[test]
    fn legacy_and_dynamic() {
        let mut old = vec![json!({}); 6];
        old[5] = json!({"email":"a@b"});
        let migrated = normalize(old).unwrap();
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0]["provider"], "Antigravity");
        assert_eq!(migrated[0]["cache_index"], 5);
        let many = (0..25)
            .map(|i| json!({"provider":"Claude","email":format!("a{i}@b")}))
            .collect();
        assert_eq!(normalize(many).unwrap().len(), 25);
        assert!(normalize(vec![]).unwrap().is_empty());
        assert!(normalize(vec![json!({"email":"a@b"})]).is_none());
    }
}
