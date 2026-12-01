use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::errors::AppResult;
use crate::metadata::reader::read_track_record;
use crate::models::track::TrackRecord;
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameFileRequest {
    pub track_id: String,
    pub old_path: String,
    pub new_file_name: String,
    pub create_backup: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameFileResult {
    pub track_id: String,
    pub old_path: String,
    pub new_path: String,
    pub success: bool,
    pub error_message: Option<String>,
    pub updated_track: Option<TrackRecord>,
}

fn has_illegal_filename_chars(name: &str) -> bool {
    name.is_empty()
        || name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        || name.chars().any(|c| c.is_control())
}

#[tauri::command]
pub async fn rename_files_batch(
    state: State<'_, AppState>,
    requests: Vec<RenameFileRequest>,
) -> AppResult<Vec<RenameFileResult>> {
    let mut results = Vec::with_capacity(requests.len());
    let mut planned_targets: HashSet<String> = HashSet::new();

    for req in requests {
        let allowed = match state.scope.ensure_allowed(Path::new(&req.old_path)) {
            Ok(p) => p,
            Err(err) => {
                results.push(RenameFileResult {
                    track_id: req.track_id,
                    old_path: req.old_path.clone(),
                    new_path: req.old_path,
                    success: false,
                    error_message: Some(err.to_string()),
                    updated_track: None,
                });
                continue;
            }
        };

        let clean_name = req.new_file_name.trim();
        if has_illegal_filename_chars(clean_name) {
            results.push(RenameFileResult {
                track_id: req.track_id,
                old_path: req.old_path.clone(),
                new_path: req.old_path,
                success: false,
                error_message: Some("Target filename contains invalid characters".to_string()),
                updated_track: None,
            });
            continue;
        }

        let Some(parent) = allowed.parent() else {
            results.push(RenameFileResult {
                track_id: req.track_id,
                old_path: req.old_path.clone(),
                new_path: req.old_path,
                success: false,
                error_message: Some("Cannot determine parent folder".to_string()),
                updated_track: None,
            });
            continue;
        };

        let target = parent.join(clean_name);
        let target_key = target.to_string_lossy().to_ascii_lowercase();
        let old_key = allowed.to_string_lossy().to_ascii_lowercase();

        if target_key == old_key {
            results.push(RenameFileResult {
                track_id: req.track_id.clone(),
                old_path: req.old_path,
                new_path: target.to_string_lossy().to_string(),
                success: true,
                error_message: None,
                updated_track: Some(read_track_record(&allowed, Some(req.track_id))),
            });
            continue;
        }

        if target.exists() || !planned_targets.insert(target_key) {
            results.push(RenameFileResult {
                track_id: req.track_id,
                old_path: req.old_path,
                new_path: target.to_string_lossy().to_string(),
                success: false,
                error_message: Some("Target filename already exists (collision prevented)".to_string()),
                updated_track: None,
            });
            continue;
        }

        state.waveform.cancel_for_path(&allowed);
        let _ = state.player.release_if_open(&allowed);

        if req.create_backup {
            let _ = state.backups.create_backup(&allowed, "Before file rename");
        }

        match std::fs::rename(&allowed, &target) {
            Ok(()) => {
                state.scope.allow_file(&target);
                let updated = read_track_record(&target, Some(req.track_id.clone()));
                results.push(RenameFileResult {
                    track_id: req.track_id,
                    old_path: req.old_path,
                    new_path: target.to_string_lossy().to_string(),
                    success: true,
                    error_message: None,
                    updated_track: Some(updated),
                });
            }
            Err(err) => {
                results.push(RenameFileResult {
                    track_id: req.track_id,
                    old_path: req.old_path,
                    new_path: target.to_string_lossy().to_string(),
                    success: false,
                    error_message: Some(err.to_string()),
                    updated_track: None,
                });
            }
        }
    }

    Ok(results)
}
