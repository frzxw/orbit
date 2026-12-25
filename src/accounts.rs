//! Import only file-backed Windows CLI sessions selected by the user.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, &'static str>;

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
    if let Some(existing) = all.get(slot)
        && (existing["provider"] != candidate["provider"]
            || existing["account"] != candidate["account"]
            || !existing["email"]
                .as_str()
                .is_some_and(|e| e.eq_ignore_ascii_case(email)))
    {
        return Err("Different account or workspace. Add another account first.");
    }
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

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::{native, providers};
    use std::{
        fs,
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
    };

    fn read(path: &Path) -> Result<Value> {
        let data =
            fs::read(path).map_err(|_| "Session not found. Sign in to the Windows CLI first.")?;
        serde_json::from_slice(&data).map_err(|_| "Unreadable CLI session.")
    }
    pub fn session(provider: &str, folder: &str) -> Result<Value> {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("No Windows profile.")?);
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
                let config = read(&named.as_ref().unwrap_or(&home).join(".claude.json"))?;
                let auth = read(
                    &named
                        .unwrap_or_else(|| home.join(".claude"))
                        .join(".credentials.json"),
                )?;
                let oauth = &auth["claudeAiOauth"];
                let refresh = oauth["refreshToken"].as_str().filter(|s| !s.is_empty());
                let expires_at = oauth["expiresAt"].as_i64().unwrap_or_default();
                let expired = expires_at <= chrono::Utc::now().timestamp_millis();
                if expired && refresh.is_none() {
                    return Err("Open Claude Code and sign in again.");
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
                let auth = read(&home.join(".gemini/antigravity-cli/antigravity-oauth-token"))?;
                Ok(json!({"email":auth["id_token_email"]}))
            }
            "Codex" => {
                let path = if folder.trim().is_empty() {
                    home.join(".codex")
                } else {
                    PathBuf::from(folder.trim().trim_matches('"'))
                };
                if !path.is_absolute() || path.to_string_lossy().starts_with(['\\', '/']) {
                    return Err("Enter a local Windows profile folder.");
                }
                let mut profile = codex(&read(&path.join("auth.json"))?)?;
                profile["home"] = json!(path);
                Ok(profile)
            }
            _ => Err("Unsupported provider."),
        }
    }
    // The provider CLI owns refresh and rotation. Reuse its latest file only
    // if both the account and the saved workspace still match.
    pub fn current_session(expected: &Value) -> Option<Value> {
        if expected.get("remote").is_some() {
            return None;
        }
        let provider = expected["provider"].as_str()?;
        let folder = expected["home"].as_str().unwrap_or_default();
        let mut candidate = session(provider, folder).ok()?;
        candidate["provider"] = expected["provider"].clone();
        candidate["home"] = expected["home"].clone();
        (candidate["email"] == expected["email"] && candidate["account"] == expected["account"])
            .then_some(candidate)
    }

    // Persist refreshed Claude OAuth tokens to both the source CLI file (when
    // identity still matches) and profiles.dpapi so single-use refresh tokens
    // stay synchronized without forcing a new browser sign-in.
    pub fn update_claude_tokens(
        expected: &Value,
        access: &str,
        refresh: Option<&str>,
        expires_at: i64,
    ) {
        let Some(email) = expected["email"].as_str() else {
            return;
        };
        if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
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
                if let Ok(config) = read(&config_path)
                    && config["oauthAccount"]["emailAddress"]
                        .as_str()
                        .is_some_and(|e| e.eq_ignore_ascii_case(email))
                    && let Ok(mut auth) = read(&creds_path)
                    && let Some(oauth) =
                        auth.get_mut("claudeAiOauth").and_then(Value::as_object_mut)
                {
                    oauth.insert("accessToken".into(), json!(access));
                    oauth.insert("expiresAt".into(), json!(expires_at));
                    if let Some(token) = refresh.filter(|s| !s.is_empty()) {
                        oauth.insert("refreshToken".into(), json!(token));
                    }
                    if let Ok(mut bytes) = serde_json::to_vec(&auth) {
                        let tmp = creds_path.with_extension("json.tmp");
                        let is_symlink = fs::symlink_metadata(&creds_path)
                            .is_ok_and(|m| m.file_type().is_symlink());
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
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            return;
        };
        let dir = local.join("QuotaIsland");
        let path = dir.join("profiles.dpapi");
        let Ok(_lock) = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(dir.join("profiles.dpapi.lock"))
        else {
            return;
        };
        let Some(mut all) = native::profiles() else {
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
        if updated && let Ok(encrypted) = native::encrypt(&all) {
            let tmp = dir.join("profiles.dpapi.new");
            if fs::write(&tmp, encrypted).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn change(
        slot: usize,
        provider: &str,
        folder: &str,
        unlink: bool,
        expected: &str,
        reviewed: Option<(String, Option<String>)>,
    ) -> Result<providers::Update> {
        let dir =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Windows storage unavailable.")?)
                .join("QuotaIsland");
        let path = dir.join("profiles.dpapi");
        let err = "Unable to save the Windows profile.";
        fs::create_dir_all(&dir).map_err(|_| err)?;
        let before = match fs::read(&path) {
            Ok(data) => Some(data),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => return Err(err),
        };
        let mut all = if before.is_some() {
            native::profiles().ok_or("Cannot unlock profiles under this Windows user.")?
        } else {
            Vec::new()
        };
        let current = all.get(slot);
        if slot > all.len()
            || current.map_or(!expected.is_empty() || unlink, |p| {
                p["email"] != expected || p["provider"] != provider
            })
        {
            return Err("Profiles changed. Restart Orbit.");
        }
        let update = if unlink {
            all.remove(slot);
            (slot, Err("Not linked"), None)
        } else {
            let mut candidate = session(provider, folder)?;
            let (email, workspace) = reviewed.ok_or("Check the session before linking.")?;
            if candidate["email"] != email || candidate["account"].as_str() != workspace.as_deref()
            {
                return Err("Session changed. Go back and check the account again.");
            }
            candidate["provider"] = json!(provider);
            if provider != "Codex" {
                candidate["home"] = json!(folder);
            }
            validate(&all, slot, &candidate)?;
            let result = providers::probe(slot, &candidate);
            result.1?;
            if current_session(&candidate).is_none() {
                return Err("Session changed during verification. Check the account again.");
            }
            if let Some(old) = all.get_mut(slot) {
                candidate["cache_index"] = old["cache_index"].clone();
                candidate["skip_cache"] = old["skip_cache"].clone();
                *old = candidate;
            } else {
                candidate["skip_cache"] = json!(true);
                all.push(candidate);
            }
            result
        };
        let _lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(dir.join("profiles.dpapi.lock"))
            .map_err(|_| "Accounts busy. Try again.")?;
        match fs::read(&path) {
            Ok(data) if Some(data.as_slice()) == before.as_deref() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && before.is_none() => {}
            _ => return Err("Profiles changed. Restart Orbit."),
        }
        let tmp = dir.join("profiles.dpapi.new");
        fs::write(&tmp, native::encrypt(&all)?).map_err(|_| err)?;
        fs::rename(tmp, path).map_err(|_| err)?;
        Ok(update)
    }
}
#[cfg(windows)]
pub use windows::{change, current_session, session, update_claude_tokens};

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
    fn identity_is_scoped_by_provider_and_workspace() {
        let all = vec![json!({"provider":"Codex","email":"a@b","account":"one"})];
        assert!(validate(&all, 0, &all[0]).is_ok());
        assert!(validate(&all, 1, &all[0]).is_err());
        assert!(
            validate(
                &all,
                0,
                &json!({"provider":"Codex","email":"a@b","account":"two"})
            )
            .is_err()
        );
        assert!(validate(&all, 1, &json!({"provider":"Claude","email":"a@b"})).is_ok());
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
