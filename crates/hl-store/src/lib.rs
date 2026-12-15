//! Local persistence: versioned documents with atomic writes.
//!
//! Store layout (per-user app-data dir):
//! `hyperlink/store/<name>.json` plus `.<name>.json.tmp` during writes
//! and `<name>.json.bak` backups. Writes are write-temp → fsync →
//! rename; a corrupt file falls back to `.bak`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use serde::{Serialize, de::DeserializeOwned};

/// Persistence errors.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// I/O failure (message from the OS).
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Serialization failure.
    #[error("serialize: {0}")]
    Serialize(#[from] serde_json::Error),
    /// Document exists but neither main nor backup parses.
    #[error("corrupt store document: {path}")]
    Corrupt {
        /// Offending file.
        path: PathBuf,
    },
}

/// A single-document JSON store with atomic replace and backup.
pub struct JsonStore {
    dir: PathBuf,
}

impl JsonStore {
    /// Open (create) a store under `dir`.
    ///
    /// # Errors
    /// Fails when the directory cannot be created.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let dir: PathBuf = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn path_for(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// Atomically write `doc`.
    ///
    /// # Errors
    /// Fails on serialization errors or any filesystem error during the
    /// temp-write/rename sequence.
    pub fn save<T: Serialize>(&self, name: &str, doc: &T) -> Result<(), StoreError> {
        let path = self.path_for(name);
        let tmp = self.dir.join(format!(".{name}.json.tmp"));
        let data = serde_json::to_vec_pretty(doc)?;
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&data)?;
            f.sync_all()?;
        }
        if path.exists() {
            let bak = self.dir.join(format!("{name}.json.bak"));
            fs::copy(&path, &bak)?;
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Load `doc`, falling back to the `.bak` when the main file is
    /// corrupt.
    ///
    /// # Errors
    /// Fails on filesystem errors, or with [`StoreError::Corrupt`] when
    /// neither the main document nor the backup parses.
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, StoreError> {
        let path = self.path_for(name);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let restored =
            serde_json::from_slice::<T>(&bytes).or_else(|_| -> Result<T, StoreError> {
                let bak = self.dir.join(format!("{name}.json.bak"));
                let bytes = fs::read(&bak).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        StoreError::Corrupt { path: path.clone() }
                    } else {
                        e.into()
                    }
                })?;
                serde_json::from_slice(&bytes).map_err(StoreError::from)
            })?;
        Ok(Some(restored))
    }

    /// Absolute path of a document (for tests and diagnostics).
    #[must_use]
    pub fn path(&self, name: &str) -> PathBuf {
        self.path_for(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
    struct Doc {
        v: u32,
    }

    #[test]
    fn save_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("hl-store-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JsonStore::open(&dir).expect("open");
        store.save("doc", &Doc { v: 7 }).expect("save");
        let loaded: Doc = store.load("doc").expect("load").expect("present");
        assert_eq!(loaded, Doc { v: 7 });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_doc_is_none() {
        let dir = std::env::temp_dir().join(format!("hl-store-none-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JsonStore::open(&dir).expect("open");
        let loaded: Option<Doc> = store.load("nope").expect("load");
        assert!(loaded.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_main_falls_back_to_backup() {
        let dir = std::env::temp_dir().join(format!("hl-store-bak-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JsonStore::open(&dir).expect("open");
        store.save("doc", &Doc { v: 1 }).expect("save v1");
        store.save("doc", &Doc { v: 2 }).expect("save v2");
        fs::write(store.path("doc"), b"{ not json").expect("corrupt");
        let loaded: Doc = store.load("doc").expect("load").expect("present");
        assert_eq!(loaded, Doc { v: 1 }); // backup holds the previous doc
        let _ = fs::remove_dir_all(&dir);
    }
}
