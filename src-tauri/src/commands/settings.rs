use tauri::State;

use crate::errors::{AppResult, TagDeckError};
use crate::models::settings::{AppSettings, FormatCapabilityMatrix};
use crate::state::AppState;

#[tauri::command]
pub fn get_capabilities_matrix(state: State<'_, AppState>) -> AppResult<FormatCapabilityMatrix> {
    Ok(state.capabilities.clone())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AppResult<AppSettings> {
    state
        .save_settings(settings)
        .map_err(|e| TagDeckError::Io(e.to_string()))
}
