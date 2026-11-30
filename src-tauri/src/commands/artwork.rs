use std::path::Path;

use base64::Engine;
use tauri::State;

use crate::errors::{AppResult, TagDeckError};
use crate::metadata::artwork::{
    decode_base64_payload, inspect_image_bytes as inspect_image_bytes_inner,
    transform_artwork as run_transform, ArtworkTransformRequest, ArtworkTransformResponse,
};
use crate::metadata::reader::extract_artworks_from_path;
use crate::models::tags::ArtworkItem;
use crate::state::AppState;

#[tauri::command]
pub async fn get_track_artworks(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Vec<ArtworkItem>> {
    let allowed = state.scope.ensure_allowed(Path::new(&path))?;
    tokio::task::spawn_blocking(move || extract_artworks_from_path(&allowed))
        .await
        .map_err(|e| TagDeckError::Io(e.to_string()))?
}

#[tauri::command]
pub fn inspect_image_bytes(data_base64: String) -> AppResult<ArtworkTransformResponse> {
    inspect_image_bytes_inner(&data_base64)
}

#[tauri::command]
pub async fn read_image_file(image_path: String) -> AppResult<ArtworkTransformResponse> {
    let path = Path::new(&image_path);
    if !path.exists() {
        return Err(TagDeckError::FileNotFound(image_path));
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        return Err(TagDeckError::ImageError(
            "Only JPEG, PNG, and WebP artwork files are supported".to_string(),
        ));
    }
    let bytes = tokio::fs::read(path).await?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    inspect_image_bytes_inner(&b64)
}

#[tauri::command]
pub async fn export_artwork_file(data_base64: String, dest_path: String) -> AppResult<()> {
    let bytes = decode_base64_payload(&data_base64)?;
    tokio::fs::write(&dest_path, bytes).await?;
    Ok(())
}

#[tauri::command]
pub async fn transform_artwork(
    request: ArtworkTransformRequest,
) -> AppResult<ArtworkTransformResponse> {
    tokio::task::spawn_blocking(move || run_transform(&request))
        .await
        .map_err(|e| TagDeckError::ImageError(e.to_string()))?
}
