use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::writer::write_track_atomically;
use crate::models::settings::{BackupPolicy, Id3VersionPolicy};
use crate::models::tags::SaveTrackRequest;
use crate::models::track::SaveResultItem;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveProgressEvent {
    job_id: String,
    processed: usize,
    total: usize,
    current_file: String,
}

#[tauri::command]
pub async fn save_tracks_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    requests: Vec<SaveTrackRequest>,
    job_id: String,
) -> AppResult<Vec<SaveResultItem>> {
    let total = requests.len();
    let settings = state.settings.read().clone();
    let should_backup = match settings.backup_policy {
        BackupPolicy::Never => false,
        BackupPolicy::BatchOnly => total > 1,
        BackupPolicy::Always => true,
    };

    let mut results = Vec::with_capacity(total);

    for (idx, req) in requests.into_iter().enumerate() {
        let file_name = Path::new(&req.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("track")
            .to_string();

        let _ = app.emit(
            "save://progress",
            SaveProgressEvent {
                job_id: job_id.clone(),
                processed: idx,
                total,
                current_file: file_name,
            },
        );

        let allowed = match state.scope.ensure_allowed(Path::new(&req.path)) {
            Ok(p) => p,
            Err(err) => {
                results.push(SaveResultItem {
                    track_id: req.track_id,
                    path: req.path,
                    success: false,
                    error_code: Some("PATH_NOT_ALLOWED".to_string()),
                    error_message: Some(err.to_string()),
                    warnings: Vec::new(),
                    backup_id: None,
                    updated_track: None,
                });
                continue;
            }
        };

        // Release player and waveform analyzer handles if this file is currently open so Windows file lock doesn't block write
        state.waveform.cancel_for_path(&allowed);
        let paused_playback = state.player.release_if_open(&allowed);

        let mut backup_id: Option<String> = None;
        if should_backup {
            let reason = if total > 1 { "Batch save" } else { "Single save" };
            match state.backups.create_backup(&allowed, reason) {
                Ok(b) => backup_id = Some(b.backup_id),
                Err(err) => {
                    results.push(SaveResultItem {
                        track_id: req.track_id,
                        path: req.path,
                        success: false,
                        error_code: Some("BACKUP_FAILED".to_string()),
                        error_message: Some(err.to_string()),
                        warnings: Vec::new(),
                        backup_id: None,
                        updated_track: None,
                    });
                    continue;
                }
            }
        }

        let mut norm_req = req.clone();
        norm_req.path = allowed.to_string_lossy().to_string();
        let settings_clone = settings.clone();

        let write_outcome = tokio::task::spawn_blocking(move || {
            write_track_atomically(&norm_req, &settings_clone, None)
        })
        .await
        .map_err(|e| TagDeckError::Io(e.to_string()))?;

        match write_outcome {
            Ok((updated, warnings)) => {
                // Re-cue player at the exact same position and play/pause state if we released it
                if let Some((played_id, pos_ms, was_playing)) = paused_playback {
                    let dur = updated.properties.duration_ms;
                    let _ = state.player.load_and_play(
                        played_id,
                        updated.path.clone(),
                        dur,
                        settings.player_volume,
                        settings.player_muted,
                        !was_playing,
                        if pos_ms > 0 { Some(pos_ms) } else { None },
                    );
                }

                results.push(SaveResultItem {
                    track_id: req.track_id,
                    path: req.path,
                    success: true,
                    error_code: None,
                    error_message: None,
                    warnings,
                    backup_id,
                    updated_track: Some(updated),
                });
            }
            Err(err) => {
                let code = match &err {
                    TagDeckError::FileReadOnly(_) => "READ_ONLY",
                    TagDeckError::FileLocked(_) => "FILE_LOCKED",
                    TagDeckError::ExternalModification(_) => "EXTERNAL_MODIFICATION",
                    TagDeckError::Validation(_) => "VALIDATION",
                    TagDeckError::ProtectedFrame(_) => "PROTECTED_FRAME",
                    TagDeckError::VerificationFailed { .. } => "VERIFICATION_FAILED",
                    _ => "WRITE_ERROR",
                };
                results.push(SaveResultItem {
                    track_id: req.track_id,
                    path: req.path,
                    success: false,
                    error_code: Some(code.to_string()),
                    error_message: Some(err.to_string()),
                    warnings: Vec::new(),
                    backup_id,
                    updated_track: None,
                });
            }
        }
    }

    let _ = app.emit(
        "save://progress",
        SaveProgressEvent {
            job_id,
            processed: total,
            total,
            current_file: String::new(),
        },
    );

    Ok(results)
}

#[tauri::command]
pub async fn convert_id3_version(
    state: State<'_, AppState>,
    track_id: String,
    path: String,
    target_version: String,
    expected_modified_ms: i64,
) -> AppResult<SaveResultItem> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    let policy = match target_version.as_str() {
        "v23" => Id3VersionPolicy::V23,
        "v24" => Id3VersionPolicy::V24,
        _ => {
            return Err(TagDeckError::Validation(format!(
                "Invalid ID3v2 target version: {}",
                target_version
            )));
        }
    };

    state.waveform.cancel_for_path(&allowed);
    let _ = state.player.release_if_open(&allowed);
    let backup = state
        .backups
        .create_backup(&allowed, &format!("ID3 conversion to {}", target_version))
        .ok();

    let req = SaveTrackRequest {
        track_id: track_id.clone(),
        path: allowed.to_string_lossy().to_string(),
        expected_modified_ms,
        fields: HashMap::new(),
        raw_mutations: Vec::new(),
        artwork_op: Default::default(),
    };
    let settings = state.settings.read().clone();
    let outcome = tokio::task::spawn_blocking(move || {
        write_track_atomically(&req, &settings, Some(policy))
    })
    .await
    .map_err(|e| TagDeckError::Io(e.to_string()))?;

    match outcome {
        Ok((updated, warnings)) => Ok(SaveResultItem {
            track_id,
            path,
            success: true,
            error_code: None,
            error_message: None,
            warnings,
            backup_id: backup.map(|b| b.backup_id),
            updated_track: Some(updated),
        }),
        Err(err) => Ok(SaveResultItem {
            track_id,
            path,
            success: false,
            error_code: Some("CONVERT_FAILED".to_string()),
            error_message: Some(err.to_string()),
            warnings: Vec::new(),
            backup_id: backup.map(|b| b.backup_id),
            updated_track: None,
        }),
    }
}
