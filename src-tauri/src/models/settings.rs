use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::tags::{AudioFormat, FieldSupportLevel, MetadataFieldKey};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldCapabilityInfo {
    pub level: FieldSupportLevel,
    pub target_tag: String,
    pub note: Option<String>,
}

pub type FormatCapabilityMatrix = HashMap<AudioFormat, HashMap<MetadataFieldKey, FieldCapabilityInfo>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyNotation {
    Traditional,
    Camelot,
    OpenKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Id3VersionPolicy {
    Preserve,
    V23,
    V24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupPolicy {
    Never,
    BatchOnly,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    Es,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WaveformColorMode {
    #[serde(rename = "3band")]
    #[default]
    ThreeBand,
    #[serde(rename = "rgb")]
    Rgb,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub language: AppLanguage,
    pub key_display_notation: KeyNotation,
    pub key_storage_notation: KeyNotation,
    pub id3_version_policy: Id3VersionPolicy,
    pub backup_policy: BackupPolicy,
    pub default_artwork_size: u32,
    pub visible_columns: Vec<String>,
    pub recursive_import: bool,
    pub last_used_folder: Option<String>,
    pub player_volume: f32,
    pub player_muted: bool,
    #[serde(default)]
    pub waveform_color_mode: WaveformColorMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            language: AppLanguage::Es,
            key_display_notation: KeyNotation::Camelot,
            key_storage_notation: KeyNotation::Traditional,
            id3_version_policy: Id3VersionPolicy::Preserve,
            backup_policy: BackupPolicy::BatchOnly,
            default_artwork_size: 1000,
            visible_columns: vec![
                "artwork".into(),
                "title".into(),
                "artist".into(),
                "album".into(),
                "genre".into(),
                "bpm".into(),
                "key".into(),
                "duration".into(),
                "format".into(),
                "bitrate".into(),
                "year".into(),
                "status".into(),
            ],
            recursive_import: true,
            last_used_folder: None,
            player_volume: 0.85,
            player_muted: false,
            waveform_color_mode: WaveformColorMode::ThreeBand,
        }
    }
}
