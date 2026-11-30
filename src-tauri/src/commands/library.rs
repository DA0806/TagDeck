use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::errors::AppResult;
use crate::filesystem::scanner::scan_and_import;
use crate::metadata::reader::read_track_record;
use crate::models::track::{ImportResult, TrackRecord};
use crate::state::AppState;

#[tauri::command]
pub async fn import_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    recursive: bool,
    job_id: String,
) -> AppResult<ImportResult> {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    state
        .import_cancellations
        .write()
        .insert(job_id.clone(), cancel_flag.clone());

    let result = scan_and_import(&app, &state.scope, paths, recursive, job_id.clone(), cancel_flag).await;

    state.import_cancellations.write().remove(&job_id);
    Ok(result)
}

#[tauri::command]
pub fn cancel_import_job(state: State<'_, AppState>, job_id: String) -> AppResult<()> {
    if let Some(flag) = state.import_cancellations.read().get(&job_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn reload_track(
    state: State<'_, AppState>,
    track_id: String,
    path: String,
) -> AppResult<TrackRecord> {
    let validated = state.scope.ensure_allowed(std::path::Path::new(&path))?;
    let record = tokio::task::spawn_blocking(move || read_track_record(&validated, Some(track_id)))
        .await
        .map_err(|e| crate::errors::TagDeckError::Io(e.to_string()))?;
    Ok(record)
}

#[tauri::command]
pub fn remove_session_paths(state: State<'_, AppState>, paths: Vec<String>) -> AppResult<()> {
    let current = state.player.get_status().ok();
    if let Some(st) = current {
        if let Some(active_path) = st.path {
            if paths.iter().any(|p| p.eq_ignore_ascii_case(&active_path)) {
                let _ = state.player.stop();
            }
        }
    }
    if paths.is_empty() {
        state.scope.clear();
    } else {
        let _ = PathBuf::new();
        state.scope.remove_files(&paths);
    }
    Ok(())
}
