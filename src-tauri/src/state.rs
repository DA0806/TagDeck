use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::audio::player::AudioPlayerHandle;
use crate::audio::waveform::WaveformManager;
use crate::filesystem::backups::BackupManager;
use crate::filesystem::scope::SessionScope;
use crate::models::settings::{AppSettings, FormatCapabilityMatrix};
use crate::metadata::capabilities::build_capability_matrix;

pub struct AppState {
    pub scope: SessionScope,
    pub settings: RwLock<AppSettings>,
    pub settings_path: PathBuf,
    pub backups: BackupManager,
    pub player: AudioPlayerHandle,
    pub waveform: Arc<WaveformManager>,
    pub capabilities: FormatCapabilityMatrix,
    pub import_cancellations: RwLock<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    pub fn new(app_config_dir: PathBuf, app_data_dir: PathBuf) -> Self {
        let settings_path = app_config_dir.join("settings.json");
        let settings = load_settings_from_disk(&settings_path);
        let backups = BackupManager::new(app_data_dir.join("backups"));
        let waveform = Arc::new(WaveformManager::new(app_data_dir.join("waveform_cache")));

        Self {
            scope: SessionScope::default(),
            settings: RwLock::new(settings),
            settings_path,
            backups,
            player: AudioPlayerHandle::spawn(),
            waveform,
            capabilities: build_capability_matrix(),
            import_cancellations: RwLock::new(HashMap::new()),
        }
    }

    pub fn save_settings(&self, next: AppSettings) -> std::io::Result<AppSettings> {
        if let Some(parent) = self.settings_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&next)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&self.settings_path, json)?;
        *self.settings.write() = next.clone();
        Ok(next)
    }
}

fn load_settings_from_disk(path: &PathBuf) -> AppSettings {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}
