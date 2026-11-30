use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use walkdir::WalkDir;

use crate::filesystem::scope::{clean_display_path, normalize_key, SessionScope};
use crate::metadata::reader::{is_supported_extension, read_track_record};
use crate::models::track::{ImportErrorItem, ImportProgressEvent, ImportResult, TrackRecord};

pub async fn scan_and_import(
    app: &AppHandle,
    scope: &SessionScope,
    paths: Vec<String>,
    recursive: bool,
    job_id: String,
    cancel_flag: Arc<AtomicBool>,
) -> ImportResult {
    let mut candidate_files: Vec<PathBuf> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut skipped_duplicates = 0usize;
    let mut errors: Vec<ImportErrorItem> = Vec::new();

    for raw in paths {
        if cancel_flag.load(Ordering::Relaxed) {
            return ImportResult {
                tracks: Vec::new(),
                skipped_duplicates,
                errors,
                cancelled: true,
            };
        }
        let path = PathBuf::from(&raw);
        if !path.exists() {
            errors.push(ImportErrorItem {
                path: raw,
                message: "Path does not exist".to_string(),
            });
            continue;
        }

        if path.is_file() {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if is_supported_extension(&ext) {
                let key = normalize_key(&path);
                if seen_keys.insert(key) {
                    scope.allow_file(&path);
                    candidate_files.push(clean_display_path(&path));
                } else {
                    skipped_duplicates += 1;
                }
            } else {
                // Still import unknown/unsupported explicitly dropped files so user gets clear feedback
                let key = normalize_key(&path);
                if seen_keys.insert(key) {
                    scope.allow_file(&path);
                    candidate_files.push(clean_display_path(&path));
                }
            }
        } else if path.is_dir() {
            scope.allow_dir(&path);
            let max_depth = if recursive { usize::MAX } else { 1 };
            for entry in WalkDir::new(&path)
                .max_depth(max_depth)
                .follow_links(false)
                .into_iter()
                .filter_map(Result::ok)
            {
                if cancel_flag.load(Ordering::Relaxed) {
                    break;
                }
                let p = entry.path();
                if p.is_file() {
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if is_supported_extension(&ext) {
                        let key = normalize_key(p);
                        if seen_keys.insert(key) {
                            scope.allow_file(p);
                            candidate_files.push(clean_display_path(p));
                        } else {
                            skipped_duplicates += 1;
                        }
                    }
                }
            }
        }
    }

    let total = candidate_files.len();
    if total == 0 {
        return ImportResult {
            tracks: Vec::new(),
            skipped_duplicates,
            errors,
            cancelled: cancel_flag.load(Ordering::Relaxed),
        };
    }

    let concurrency = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4);
    let semaphore = Arc::new(Semaphore::new(concurrency));
    let processed = Arc::new(AtomicUsize::new(0));
    let added = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));

    let mut handles = Vec::with_capacity(total);
    for file_path in candidate_files {
        let sem = semaphore.clone();
        let cancel = cancel_flag.clone();
        let proc_cnt = processed.clone();
        let add_cnt = added.clone();
        let fail_cnt = failed.clone();
        let app_handle = app.clone();
        let jid = job_id.clone();

        handles.push(tokio::spawn(async move {
            let Ok(_permit) = sem.acquire().await else {
                return None;
            };
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let path_clone = file_path.clone();
            let record: TrackRecord =
                tokio::task::spawn_blocking(move || read_track_record(&path_clone, None))
                    .await
                    .ok()?;

            if record.status == crate::models::track::TrackStatusKind::Corrupted
                || record.status == crate::models::track::TrackStatusKind::Unsupported
            {
                fail_cnt.fetch_add(1, Ordering::Relaxed);
            } else {
                add_cnt.fetch_add(1, Ordering::Relaxed);
            }

            let done = proc_cnt.fetch_add(1, Ordering::Relaxed) + 1;
            if done == total || done.is_multiple_of(4) {
                let _ = app_handle.emit(
                    "import://progress",
                    ImportProgressEvent {
                        job_id: jid,
                        processed: done,
                        total,
                        current_file: record.file_name.clone(),
                        added_count: add_cnt.load(Ordering::Relaxed),
                        failed_count: fail_cnt.load(Ordering::Relaxed),
                    },
                );
            }
            Some(record)
        }));
    }

    let mut tracks = Vec::with_capacity(total);
    for handle in handles {
        if let Ok(Some(track)) = handle.await {
            tracks.push(track);
        }
    }

    tracks.sort_by_key(|a| a.file_name.to_lowercase());

    ImportResult {
        tracks,
        skipped_duplicates,
        errors,
        cancelled: cancel_flag.load(Ordering::Relaxed),
    }
}
