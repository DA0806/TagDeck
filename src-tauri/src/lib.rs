pub mod audio;
pub mod commands;
pub mod errors;
pub mod filesystem;
pub mod metadata;
pub mod models;
pub mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("tagdeck-config"));
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("tagdeck-data"));

            // Support optional portable mode when portable.marker sits next to the executable
            let (resolved_config, resolved_data) = if let Ok(exe) = std::env::current_exe() {
                if let Some(exe_dir) = exe.parent() {
                    if exe_dir.join("portable.marker").exists() {
                        let p = exe_dir.join("TagDeckData");
                        (p.clone(), p)
                    } else {
                        (config_dir, data_dir)
                    }
                } else {
                    (config_dir, data_dir)
                }
            } else {
                (config_dir, data_dir)
            };

            app.manage(state::AppState::new(resolved_config, resolved_data));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_capabilities_matrix,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::library::import_paths,
            commands::library::cancel_import_job,
            commands::library::reload_track,
            commands::library::remove_session_paths,
            commands::metadata::save_tracks_batch,
            commands::metadata::convert_id3_version,
            commands::batch::rename_files_batch,
            commands::artwork::get_track_artworks,
            commands::artwork::read_image_file,
            commands::artwork::export_artwork_file,
            commands::artwork::transform_artwork,
            commands::artwork::inspect_image_bytes,
            commands::backups::list_backups,
            commands::backups::restore_backup,
            commands::backups::delete_backup,
            commands::player::player_load_and_play,
            commands::player::player_toggle_play_pause,
            commands::player::player_stop,
            commands::player::player_seek,
            commands::player::player_set_volume,
            commands::player::player_get_status,
            commands::player::start_track_waveform,
            commands::player::cancel_track_waveform,
            commands::player::allow_audio_asset_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
