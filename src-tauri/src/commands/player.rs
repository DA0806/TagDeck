use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::audio::player::PlaybackStatus;
use crate::audio::waveform::WaveformStartResponse;
use crate::errors::AppResult;
use crate::metadata::reader::read_track_record;
use crate::state::AppState;

#[tauri::command]
pub async fn player_load_and_play(
    state: State<'_, AppState>,
    track_id: String,
    path: String,
    volume: f32,
    muted: bool,
) -> AppResult<PlaybackStatus> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    let record = read_track_record(&allowed, Some(track_id.clone()));
    state.player.load_and_play(
        track_id,
        allowed.to_string_lossy().to_string(),
        record.properties.duration_ms,
        volume,
        muted,
        false,
        None,
    )
}

#[tauri::command]
pub fn player_toggle_play_pause(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.player.toggle_play_pause()
}

#[tauri::command]
pub fn player_stop(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.player.stop()
}

#[tauri::command]
pub fn player_seek(
    state: State<'_, AppState>,
    position_ms: u64,
    track_id: Option<String>,
) -> AppResult<PlaybackStatus> {
    state.player.seek(position_ms, track_id)
}

#[tauri::command]
pub fn player_set_volume(
    state: State<'_, AppState>,
    volume: f32,
    muted: bool,
) -> AppResult<PlaybackStatus> {
    state.player.set_volume(volume, muted)
}

#[tauri::command]
pub fn player_get_status(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.player.get_status()
}

#[tauri::command]
pub async fn start_track_waveform(
    app: AppHandle,
    state: State<'_, AppState>,
    track_id: String,
    path: String,
    duration_ms: u64,
    request_id: String,
    bins: Option<usize>,
) -> AppResult<WaveformStartResponse> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    let app_handle = app.clone();
    Ok(state.waveform.start_analysis(
        track_id,
        allowed,
        duration_ms,
        bins,
        request_id,
        move |event| {
            let _ = app_handle.emit("waveform://progress", event);
        },
    ))
}

#[tauri::command]
pub fn cancel_track_waveform(state: State<'_, AppState>, request_id: Option<String>) {
    match request_id {
        Some(id) => state.waveform.cancel_except(Some(&id)),
        None => state.waveform.cancel_except(None),
    }
}

/// Grants Tauri asset protocol read access for a single verified session-allowed audio file
/// (used only as a controlled WebView fallback when native Symphonia playback is unsupported).
#[tauri::command]
pub fn allow_audio_asset_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<String> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    let _ = app.asset_protocol_scope().allow_file(&allowed);
    Ok(allowed.to_string_lossy().to_string())
}
