use std::path::Path;

use base64::Engine;
use serde::Serialize;
use tauri::State;

use crate::audio::player::PlaybackStatus;
use crate::audio::waveform::extract_waveform_peaks;
use crate::errors::{AppResult, TagDeckError};
use crate::metadata::reader::read_track_record;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioBlobPayload {
    pub mime_type: String,
    pub data_base64: String,
}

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
pub fn player_seek(state: State<'_, AppState>, position_ms: u64) -> AppResult<PlaybackStatus> {
    state.player.seek(position_ms)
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
pub async fn get_track_waveform(
    state: State<'_, AppState>,
    path: String,
    bins: usize,
) -> AppResult<Vec<f32>> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    tokio::task::spawn_blocking(move || extract_waveform_peaks(&allowed, bins))
        .await
        .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?
}

#[tauri::command]
pub async fn read_audio_base64(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<AudioBlobPayload> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    let ext = allowed
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime_type = match ext.as_str() {
        "opus" => "audio/ogg; codecs=opus",
        "ogg" | "oga" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "m4a" | "mp4" => "audio/mp4",
        _ => "application/octet-stream",
    }
    .to_string();

    let bytes = tokio::fs::read(&allowed).await?;
    Ok(AudioBlobPayload {
        mime_type,
        data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
    })
}
