use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;

use crate::errors::{AppResult, TagDeckError};
use crate::filesystem::atomic::{atomic_replace, copy_to_temp_sibling};
use crate::models::track::BackupEntry;

const INDEX_FILE: &str = "backups_index.json";

pub struct BackupManager {
    root_dir: PathBuf,
}

impl BackupManager {
    pub fn new(root_dir: PathBuf) -> Self {
        Self { root_dir }
    }

    fn ensure_dir(&self) -> AppResult<()> {
        if !self.root_dir.exists() {
            std::fs::create_dir_all(&self.root_dir)?;
        }
        Ok(())
    }

    fn index_path(&self) -> PathBuf {
        self.root_dir.join(INDEX_FILE)
    }

    fn load_index(&self) -> Vec<BackupEntry> {
        let idx = self.index_path();
        let Ok(raw) = std::fs::read_to_string(idx) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save_index(&self, entries: &[BackupEntry]) -> AppResult<()> {
        self.ensure_dir()?;
        let data = serde_json::to_string_pretty(entries)
            .map_err(|e| TagDeckError::BackupError(e.to_string()))?;
        std::fs::write(self.index_path(), data)?;
        Ok(())
    }

    pub fn create_backup(&self, source_path: &Path, reason: &str) -> AppResult<BackupEntry> {
        if !source_path.exists() {
            return Err(TagDeckError::FileNotFound(source_path.display().to_string()));
        }
        self.ensure_dir()?;

        let backup_id = Uuid::new_v4().to_string();
        let file_name = source_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("track.audio")
            .to_string();
        let ext = source_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("bak");
        let backup_file = self.root_dir.join(format!("{}.{}", backup_id, ext));

        std::fs::copy(source_path, &backup_file)?;
        let size = std::fs::metadata(&backup_file)?.len();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let entry = BackupEntry {
            backup_id,
            original_path: source_path.to_string_lossy().to_string(),
            backup_path: backup_file.to_string_lossy().to_string(),
            file_name,
            created_at_ms: now_ms,
            file_size_bytes: size,
            reason: reason.to_string(),
        };

        let mut entries = self.load_index();
        entries.insert(0, entry.clone());
        // Keep last 500 backup index records tidy
        if entries.len() > 500 {
            for dropped in entries.drain(500..) {
                let _ = std::fs::remove_file(dropped.backup_path);
            }
        }
        self.save_index(&entries)?;

        Ok(entry)
    }

    pub fn list_backups(&self, original_path: Option<&str>) -> Vec<BackupEntry> {
        let entries = self.load_index();
        match original_path {
            Some(target) => entries
                .into_iter()
                .filter(|e| {
                    e.original_path.eq_ignore_ascii_case(target)
                        && Path::new(&e.backup_path).exists()
                })
                .collect(),
            None => entries
                .into_iter()
                .filter(|e| Path::new(&e.backup_path).exists())
                .collect(),
        }
    }

    pub fn restore_backup(&self, backup_id: &str) -> AppResult<PathBuf> {
        let entries = self.load_index();
        let entry = entries
            .into_iter()
            .find(|e| e.backup_id == backup_id)
            .ok_or_else(|| TagDeckError::BackupError(format!("Backup '{}' not found", backup_id)))?;

        let backup_file = Path::new(&entry.backup_path);
        if !backup_file.exists() {
            return Err(TagDeckError::BackupError(format!(
                "Backup file missing on disk: {}",
                entry.backup_path
            )));
        }

        let target = PathBuf::from(&entry.original_path);
        // Copy backup onto a sibling temp file on target's volume, then atomically replace target
        let guard = copy_to_temp_sibling(&target).or_else(|_| {
            // If target was missing or deleted, copy directly into sibling temp
            let g = crate::filesystem::atomic::TempFileGuard::new_sibling(&target)?;
            std::fs::copy(backup_file, &g.path)?;
            Ok::<_, TagDeckError>(g)
        })?;
        // Overwrite guard payload with exact backup bytes
        std::fs::copy(backup_file, &guard.path)?;
        atomic_replace(guard, &target)?;
        Ok(target)
    }

    pub fn delete_backup(&self, backup_id: &str) -> AppResult<()> {
        let mut entries = self.load_index();
        if let Some(pos) = entries.iter().position(|e| e.backup_id == backup_id) {
            let removed = entries.remove(pos);
            let _ = std::fs::remove_file(&removed.backup_path);
            self.save_index(&entries)?;
        }
        Ok(())
    }
}
