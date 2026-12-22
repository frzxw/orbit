//! Normalize to remaining capacity once in the provider adapter. The display
//! mode projects that same reading onto either scale without another request.
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Mode {
    #[default]
    Remaining,
    Used,
}
impl Mode {
    pub fn percent(self, left: u8) -> u8 {
        match self {
            Self::Remaining => left,
            Self::Used => 100 - left,
        }
    }
}
pub(super) struct Preference {
    pub mode: Mode,
    pub failed: bool,
    path: Option<PathBuf>,
    demo: bool,
}
impl Preference {
    pub fn load(demo: bool) -> Self {
        let path = if demo {
            None
        } else {
            std::env::var_os("LOCALAPPDATA")
                .map(|root| PathBuf::from(root).join("Orbit/quota-view.json"))
        };
        Self::new(path, demo)
    }
    fn new(path: Option<PathBuf>, demo: bool) -> Self {
        let mode = path
            .as_ref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            mode,
            failed: false,
            path,
            demo,
        }
    }
    pub fn select(&mut self, mode: Mode) {
        self.mode = mode;
        self.failed = !self.demo
            && self
                .path
                .as_ref()
                .is_none_or(|p| Self::save(p, mode).is_err());
    }
    fn save(path: &Path, mode: Mode) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(&mode)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_are_complementary_at_every_percentage() {
        for used in 0..=100 {
            let limit = crate::data::window(&serde_json::json!({"used_percent":used})).unwrap();
            assert_eq!(Mode::Used.percent(limit.left), used);
            assert_eq!(Mode::Remaining.percent(limit.left), 100 - used);
        }
    }
    #[test]
    fn persist_and_recover_from_invalid_preferences() {
        let path = std::env::temp_dir().join(format!("orbit-view-{}.json", std::process::id()));
        fs::write(&path, "broken").unwrap();
        let load = || Preference::new(Some(path.clone()), false);
        let mut pref = load();
        assert_eq!(pref.mode, Mode::Remaining);
        pref.select(Mode::Used);
        assert_eq!(load().mode, Mode::Used);
        pref.select(Mode::Remaining);
        assert_eq!(load().mode, Mode::Remaining);
        fs::remove_file(path).unwrap();
    }
}
