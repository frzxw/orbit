//! Base user data directory shared by the desktop and CLI.
use std::path::PathBuf;

/// Holds an exclusive file lock and releases it on drop. Closing the file is not enough on
/// Unix: a child process being started briefly owns a copy, which would keep the lock.
#[allow(dead_code)]
pub struct Lock(std::fs::File);

#[allow(dead_code)]
impl Lock {
    pub fn acquire(path: &std::path::Path) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        file.try_lock()?;
        Ok(Self(file))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub fn data() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    return Some(home()?.join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(home()?.join(".local/share")))
}

#[cfg(not(windows))]
pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}
