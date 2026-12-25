use super::*;
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
struct Document {
    version: u32,
    subscriptions: Vec<Subscription>,
}
#[derive(Default)]
pub struct Store {
    path: Option<PathBuf>,
    original: Option<Vec<u8>>,
    pub items: Vec<Subscription>,
    pub error: Option<String>,
}
impl Store {
    pub fn open(demo: bool) -> Self {
        if demo {
            return Self::default();
        }
        let Some(dir) = crate::local::data() else {
            return Self {
                error: Some("Local storage unavailable.".into()),
                ..Self::default()
            };
        };
        let path = dir.join("Orbit/subscriptions.json");
        Self::load(path)
    }
    pub(super) fn load(path: PathBuf) -> Self {
        let mut store = Self {
            path: Some(path.clone()),
            ..Self::default()
        };
        match fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<Document>(&bytes) {
                Ok(doc)
                    if doc.version == 1
                        && doc.subscriptions.iter().all(|s| s.validate().is_ok()) =>
                {
                    store.original = Some(bytes);
                    store.items = doc.subscriptions;
                }
                _ => {
                    store.error = Some(
                        "Invalid subscriptions file. Restore your backup before editing.".into(),
                    )
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => store.error = Some(e.to_string()),
        }
        store
    }
    pub fn save(&mut self, items: Vec<Subscription>) -> Result<(), String> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        let mut seen = std::collections::HashSet::with_capacity(items.len());
        for item in &items {
            item.validate()?;
            if !seen.insert(item.name().to_ascii_lowercase()) {
                return Err("That provider and email already exist.".into());
            }
        }
        let Some(path) = &self.path else {
            self.items = items;
            return Ok(());
        };
        let doc = Document {
            version: 1,
            subscriptions: items,
        };
        let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
        let write = || -> io::Result<()> {
            fs::create_dir_all(path.parent().unwrap())?;
            let _lock = crate::local::Lock::acquire(&path.with_extension("lock")).map_err(|e| {
                match e.kind() {
                    io::ErrorKind::WouldBlock => {
                        io::Error::other("Orbit is saving in another window.")
                    }
                    _ => e,
                }
            })?;
            let current = match fs::read(path) {
                Ok(b) => Some(b),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            if current != self.original {
                return Err(io::Error::other(
                    "Data changed in another window. Reopen Orbit before saving.",
                ));
            }
            if let Some(b) = current {
                fs::write(path.with_extension("json.bak"), b)?;
            }
            let tmp = path.with_extension("tmp");
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(tmp, path)
        };
        write().map_err(|e| format!("Save failed. {e}"))?;
        self.original = Some(bytes);
        self.items = doc.subscriptions;
        Ok(())
    }
}
