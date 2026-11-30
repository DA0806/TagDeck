use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::errors::{AppResult, TagDeckError};

/// Ensures a temporary file created on the target volume is cleaned up if an error or panic occurs.
pub struct TempFileGuard {
    pub path: PathBuf,
    armed: bool,
}

impl TempFileGuard {
    pub fn new_sibling(target: &Path) -> AppResult<Self> {
        let parent = target.parent().ok_or_else(|| {
            TagDeckError::Io(format!("Cannot resolve parent directory for '{}'", target.display()))
        })?;
        let stem = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("track");
        let tmp_name = format!(".{}.{}.tagdeck.tmp", stem, Uuid::new_v4().simple());
        let tmp_path = parent.join(tmp_name);
        Ok(Self {
            path: tmp_path,
            armed: true,
        })
    }

    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed && self.path.exists() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub fn copy_to_temp_sibling(source: &Path) -> AppResult<TempFileGuard> {
    let guard = TempFileGuard::new_sibling(source)?;
    let mut src = File::open(source)?;
    let mut dst = File::create(&guard.path)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])?;
    }
    dst.flush()?;
    dst.sync_all()?;
    Ok(guard)
}

pub fn atomic_replace(mut guard: TempFileGuard, target: &Path) -> AppResult<()> {
    // On Windows std::fs::rename uses MoveFileExW with MOVEFILE_REPLACE_EXISTING.
    // If target permissions or transient antivirus scan locks intervene, retry briefly.
    let mut last_err = None;
    for attempt in 0..4 {
        match std::fs::rename(&guard.path, target) {
            Ok(()) => {
                guard.disarm();
                return Ok(());
            }
            Err(err) => {
                last_err = Some(err);
                if attempt < 3 {
                    std::thread::sleep(std::time::Duration::from_millis(45));
                }
            }
        }
    }

    Err(TagDeckError::Io(format!(
        "Atomic replace failed for '{}': {}",
        target.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    )))
}
