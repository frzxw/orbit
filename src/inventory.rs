//! Which models an account can use. Discovery never sends a prompt, and a cache is not proof of access.
use serde_json::Value;
use std::{fs, io::Read, path::Path};
type Result<T> = std::result::Result<T, &'static str>;

/// Model ids from `id<TAB>label` lines.
pub fn listed(text: &str) -> Result<Vec<String>> {
    let mut ids: Vec<_> = text
        .lines()
        .filter_map(|l| l.split_once('\t').map(|p| p.0))
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-/:[]".contains(&b))
        })
        .map(str::to_string)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Err("No supported model list returned.");
    }
    Ok(ids)
}

/// Models recorded by the Codex or Claude CLI in its own home directory.
pub fn cached(codex: bool, dir: &Path) -> Result<Vec<String>> {
    let (file, key, error) = if codex {
        (
            "models_cache.json",
            "models",
            "Open Codex in this profile to populate its cache.",
        )
    } else {
        (
            "settings.json",
            "availableModels",
            "Use /model in Claude Code to check access.",
        )
    };
    let mut bytes = Vec::new();
    fs::File::open(dir.join(file))
        .and_then(|f| f.take(4 * 1024 * 1024).read_to_end(&mut bytes))
        .map_err(|_| error)?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Unreadable model cache.")?;
    let mut list: Vec<String> = Vec::new();
    for value in data[key].as_array().ok_or(error)? {
        let id = if codex {
            value["slug"]
                .as_str()
                .filter(|_| value["visibility"] == "list")
        } else {
            value.as_str()
        };
        if let Some(id) = id
            && !id.is_empty()
            && id.len() <= 128
            && !id.chars().any(char::is_control)
            && !list.iter().any(|s| s == id)
        {
            list.push(id.to_owned());
        }
    }
    if list.is_empty() {
        return Err(error);
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_are_filtered_and_scoped_to_one_directory() {
        assert_eq!(
            listed("Banner\nabc\tName\r\nabc\tName\nx y\tbad").unwrap(),
            ["abc"]
        );
        assert!(listed("nothing here").is_err());
        let dir = std::env::temp_dir().join(format!("orbit-inventory-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("models_cache.json"),
            r#"{"models":[{"slug":"visible","visibility":"list"},{"slug":"hidden","visibility":"hide"}]}"#,
        )
        .unwrap();
        assert_eq!(cached(true, &dir).unwrap(), ["visible"]);
        assert!(cached(false, &dir).is_err());
        fs::write(
            dir.join("settings.json"),
            r#"{"availableModels":["sonnet","sonnet","haiku"],"other":"private"}"#,
        )
        .unwrap();
        assert_eq!(cached(false, &dir).unwrap(), ["sonnet", "haiku"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
