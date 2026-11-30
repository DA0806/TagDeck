use parking_lot::RwLock;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::errors::{AppResult, TagDeckError};

#[derive(Default)]
pub struct SessionScope {
    allowed_files: RwLock<HashSet<String>>,
    allowed_dirs: RwLock<HashSet<String>>,
}

pub fn normalize_key(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    canonical
        .to_string_lossy()
        .trim_start_matches("\\\\?\\")
        .to_ascii_lowercase()
}

pub fn clean_display_path(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = canonical.to_string_lossy();
    if let Some(stripped) = s.strip_prefix("\\\\?\\") {
        PathBuf::from(stripped)
    } else {
        canonical
    }
}

impl SessionScope {
    pub fn allow_file(&self, path: &Path) {
        self.allowed_files.write().insert(normalize_key(path));
    }

    pub fn allow_dir(&self, path: &Path) {
        self.allowed_dirs.write().insert(normalize_key(path));
    }

    pub fn remove_files(&self, paths: &[String]) {
        let mut files = self.allowed_files.write();
        for p in paths {
            files.remove(&normalize_key(Path::new(p)));
        }
    }

    pub fn clear(&self) {
        self.allowed_files.write().clear();
        self.allowed_dirs.write().clear();
    }

    pub fn ensure_allowed(&self, path: &Path) -> AppResult<PathBuf> {
        let key = normalize_key(path);
        {
            let files = self.allowed_files.read();
            if files.contains(&key) {
                return Ok(clean_display_path(path));
            }
        }
        {
            let dirs = self.allowed_dirs.read();
            let clean = clean_display_path(path);
            let clean_low = clean.to_string_lossy().to_ascii_lowercase();
            for dir in dirs.iter() {
                if clean_low.starts_with(dir) {
                    return Ok(clean);
                }
            }
        }
        Err(TagDeckError::PathNotAllowed(path.display().to_string()))
    }
}
