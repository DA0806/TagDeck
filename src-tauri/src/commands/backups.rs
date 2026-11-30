use tauri::State;

use crate::errors::AppResult;
use crate::metadata::reader::read_track_record;
use crate::models::track::{BackupEntry, TrackRecord};
use crate::state::AppState;

#[tauri::command]
pub fn list_backups(
    state: State<'_, AppState>,
    original_path: Option<String>,
) -> AppResult<Vec<BackupEntry>> {
    Ok(state.backups.list_backups(original_path.as_deref()))
}

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    backup_id: String,
) -> AppResult<TrackRecord> {
    let entries = state.backups.list_backups(None);
    if let Some(target_entry) = entries.iter().find(|e| e.backup_id == backup_id) {
        let p = std::path::Path::new(&target_entry.original_path);
        let _ = state.player.release_if_open(p);
    }

    let restored_path = state.backups.restore_backup(&backup_id)?;
    state.scope.allow_file(&restored_path);
    Ok(read_track_record(&restored_path, None))
}

#[tauri::command]
pub fn delete_backup(state: State<'_, AppState>, backup_id: String) -> AppResult<()> {
    state.backups.delete_backup(&backup_id)
}
