use serde::{Deserialize, Serialize};

use super::tags::{AudioFormat, RawTagEntry, UnifiedMetadata};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackStatusKind {
    Ok,
    Readonly,
    Corrupted,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioProperties {
    pub duration_ms: u64,
    pub format: AudioFormat,
    pub codec: String,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u8>,
    pub file_size_bytes: u64,
    pub tag_version: Option<String>,
    pub id3v2_version: Option<String>,
    pub modified_at_ms: i64,
    pub has_protected_dj_data: bool,
    pub protected_summary: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRecord {
    pub id: String,
    pub path: String,
    pub file_name: String,
    pub folder_path: String,
    pub extension: String,
    pub status: TrackStatusKind,
    pub status_message: Option<String>,
    pub is_duplicate_in_session: bool,
    pub duplicate_group_id: Option<String>,
    pub is_read_only_file: bool,
    pub artwork_count: usize,
    pub thumbnail_data_url: Option<String>,
    pub metadata: UnifiedMetadata,
    pub properties: AudioProperties,
    pub raw_tags: Vec<RawTagEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgressEvent {
    pub job_id: String,
    pub processed: usize,
    pub total: usize,
    pub current_file: String,
    pub added_count: usize,
    pub failed_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportErrorItem {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub tracks: Vec<TrackRecord>,
    pub skipped_duplicates: usize,
    pub errors: Vec<ImportErrorItem>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResultItem {
    pub track_id: String,
    pub path: String,
    pub success: bool,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub warnings: Vec<String>,
    pub backup_id: Option<String>,
    pub updated_track: Option<TrackRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub backup_id: String,
    pub original_path: String,
    pub backup_path: String,
    pub file_name: String,
    pub created_at_ms: i64,
    pub file_size_bytes: u64,
    pub reason: String,
}
