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

fn validate(all: &[Value; 6], slot: usize, candidate: &Value) -> Result<()> {
    let email = candidate["email"]
        .as_str()
        .filter(|s| s.contains('@') && !s.contains(char::is_whitespace))
        .ok_or("No account email in this session.")?;
    if let Some(existing) = all[slot]["email"].as_str()
        && (!existing.eq_ignore_ascii_case(email) || candidate["account"] != all[slot]["account"])
    {
        return Err("Different account or workspace. Choose an empty slot or unlink first.");
    }
    if slot < 4
        && all[..4].iter().enumerate().any(|(i, p)| {
            i != slot
                && p["email"]
                    .as_str()
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
        })
    {
        return Err("This Codex email is already linked. Choose another profile.");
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
    pub fn session(slot: usize, folder: &str) -> Result<Value> {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("No Windows profile.")?);
        match slot {
            4 => {
                let config = read(&home.join(".claude.json"))?;
                let auth = read(&home.join(".claude/.credentials.json"))?;
                let oauth = &auth["claudeAiOauth"];
                if oauth["expiresAt"].as_i64().unwrap_or_default()
                    <= chrono::Utc::now().timestamp_millis()
                {
                    return Err("Open Claude Code and sign in again.");
                }
                Ok(
                    json!({"email":config["oauthAccount"]["emailAddress"],"access":oauth["accessToken"]}),
                )
            }
            5 => {
                let auth = read(&home.join(".gemini/antigravity-cli/antigravity-oauth-token"))?;
                Ok(json!({"email":auth["id_token_email"]}))
            }
            _ => {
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
        }
    }
    // The provider CLI owns refresh and rotation. Reuse its latest file only
    // if both the account and the saved workspace still match.
    pub fn current_session(i: usize, expected: &Value) -> Option<Value> {
        if i >= 5 || expected["email"].as_str().is_none() {
            return None;
        }
        let folder = if i == 4 {
            ""
        } else {
            expected["home"].as_str()?
        };
        let candidate = session(i, folder).ok()?;
        (candidate["email"] == expected["email"] && candidate["account"] == expected["account"])
            .then_some(candidate)
    }

    pub fn change(
        slot: usize,
        folder: &str,
        unlink: bool,
        expected: &str,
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
            std::array::from_fn(|_| json!({}))
        };
        let current = all[slot]["email"].as_str().unwrap_or("");
        if expected != current {
            return Err("Profile changed. Restart Orbit.");
        }
        let update = if unlink {
            all[slot] = json!({"skip_cache":true});
            (slot, Err("Not linked"), None)
        } else {
            let mut candidate = session(slot, folder)?;
            validate(&all, slot, &candidate)?;
            let result = providers::probe(slot, &candidate);
            result.1?;
            candidate["skip_cache"] = json!(current.is_empty() || all[slot]["skip_cache"] == true);
            all[slot] = candidate;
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
pub use windows::{change, current_session, session};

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
        let mut all: [Value; 6] = Default::default();
        all[0] = json!({"email":"alex@example.org","account":"first"});
        assert!(validate(&all, 0, &all[0]).is_ok());
        assert!(validate(&all, 1, &all[0]).is_err());
        assert!(
            validate(
                &all,
                0,
                &json!({"email":"alex@example.org","account":"other"})
            )
            .is_err()
        );
        assert!(validate(&all, 4, &json!({"email":"alex@example.org"})).is_ok());
    }
}
