use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};
use tokio::sync::Semaphore;

use crate::audio::decoder::OpenedAudioStream;
use crate::audio::waveform::accumulator::{AccumulatorConfig, StreamingWaveformAccumulator};
use crate::audio::waveform::cache::WaveformCache;
use crate::audio::waveform::types::{
    ChannelMixMode, NormalizationMode, WaveformData, WaveformProgressEvent, WaveformStartResponse,
    DEFAULT_WAVEFORM_BINS, LONG_TRACK_THRESHOLD_MS, LONG_TRACK_WAVEFORM_BINS,
};
use crate::errors::{AppResult, TagDeckError};
use crate::filesystem::scope::normalize_key;

const MAX_CONCURRENT_ANALYSES: usize = 2;
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(120);
const CANCEL_CHECK_INTERVAL_CHUNKS: usize = 32;

struct ActiveJob {
    path_key: String,
    cancel: Arc<AtomicBool>,
    done: Arc<(Mutex<bool>, Condvar)>,
}

/// Manages concurrent background multiband waveform analysis with cancellation,
/// request-ID / track-ID race protection, progressive snapshot callbacks,
/// persistent content-addressed caching, and synchronous file-lock release before tag writes.
pub struct WaveformManager {
    cache: Arc<WaveformCache>,
    semaphore: Arc<Semaphore>,
    active_jobs: Arc<Mutex<HashMap<String, ActiveJob>>>,
}

impl WaveformManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache: Arc::new(WaveformCache::new(cache_dir)),
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_ANALYSES)),
            active_jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn recommended_bins(duration_ms: u64) -> usize {
        if duration_ms >= LONG_TRACK_THRESHOLD_MS {
            LONG_TRACK_WAVEFORM_BINS
        } else {
            DEFAULT_WAVEFORM_BINS
        }
    }

    /// Cancels all active waveform jobs except `keep_request_id` (used when user switches tracks rapidly).
    pub fn cancel_except(&self, keep_request_id: Option<&str>) {
        let jobs = self.active_jobs.lock();
        for (req_id, job) in jobs.iter() {
            if keep_request_id != Some(req_id.as_str()) {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Cancels any active waveform analysis reading `path` and waits until its file handle is dropped
    /// so Windows atomic file replacement during metadata saving never fails with `FILE_LOCKED`.
    pub fn cancel_for_path(&self, path: &Path) {
        let target_key = normalize_key(path);
        let waiters: Vec<Arc<(Mutex<bool>, Condvar)>> = {
            let jobs = self.active_jobs.lock();
            jobs.values()
                .filter(|j| j.path_key == target_key)
                .map(|j| {
                    j.cancel.store(true, Ordering::SeqCst);
                    Arc::clone(&j.done)
                })
                .collect()
        };

        for done_pair in waiters {
            let (lock, cvar) = &*done_pair;
            let mut finished = lock.lock();
            while !*finished {
                cvar.wait(&mut finished);
            }
        }
    }

    /// Starts progressive analysis (or returns immediately on cache hit).
    /// `emit` is invoked with `WaveformProgressEvent` updates on the background worker.
    pub fn start_analysis<F>(
        self: &Arc<Self>,
        track_id: String,
        path: PathBuf,
        duration_hint_ms: u64,
        requested_bins: Option<usize>,
        request_id: String,
        emit: F,
    ) -> WaveformStartResponse
    where
        F: Fn(WaveformProgressEvent) + Send + Sync + 'static,
    {
        let target_bins = requested_bins
            .unwrap_or_else(|| Self::recommended_bins(duration_hint_ms))
            .clamp(256, 8192);

        // Cancel older jobs when starting a fresh track request
        self.cancel_except(Some(&request_id));

        // Fast non-blocking stat check only (memory LRU -> disk stat alias).
        // Content SHA-256 fallback runs on the background worker so UI/async IPC stays responsive.
        if let Some((cached, _sha)) = self.cache.get_fast_stat(&path, &track_id, target_bins) {
            return WaveformStartResponse {
                request_id,
                track_id,
                cache_hit: true,
                waveform: Some(cached),
            };
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new((Mutex::new(false), Condvar::new()));
        let path_key = normalize_key(&path);

        {
            let mut jobs = self.active_jobs.lock();
            jobs.insert(
                request_id.clone(),
                ActiveJob {
                    path_key,
                    cancel: Arc::clone(&cancel),
                    done: Arc::clone(&done),
                },
            );
        }

        let manager = Arc::clone(self);
        let req_clone = request_id.clone();
        let tid_clone = track_id.clone();
        let emit = Arc::new(emit);

        // Use Tauri's managed runtime handle so callers on any OS thread (including Win32 main UI
        // or plain sync test threads) never panic with "no reactor running".
        tauri::async_runtime::spawn(async move {
            let permit = match manager.semaphore.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => return,
            };

            if cancel.load(Ordering::SeqCst) {
                manager.finish_job(&req_clone, &done);
                emit(WaveformProgressEvent {
                    request_id: req_clone,
                    track_id: tid_clone,
                    path: path.to_string_lossy().to_string(),
                    status: "cancelled".to_string(),
                    progress_ratio: 0.0,
                    waveform: None,
                    error: None,
                });
                drop(permit);
                return;
            }

            let cache = Arc::clone(&manager.cache);
            let cancel_blocking = Arc::clone(&cancel);
            let req_blocking = req_clone.clone();
            let tid_blocking = tid_clone.clone();
            let path_blocking = path.clone();
            let emit_blocking = Arc::clone(&emit);

            let outcome = tauri::async_runtime::spawn_blocking(move || {
                analyze_file_progressive(
                    &path_blocking,
                    &tid_blocking,
                    duration_hint_ms,
                    target_bins,
                    &cancel_blocking,
                    |progress_ratio, snap| {
                        emit_blocking(WaveformProgressEvent {
                            request_id: req_blocking.clone(),
                            track_id: tid_blocking.clone(),
                            path: path_blocking.to_string_lossy().to_string(),
                            status: if snap.complete {
                                "complete".to_string()
                            } else {
                                "processing".to_string()
                            },
                            progress_ratio,
                            waveform: Some(snap),
                            error: None,
                        });
                    },
                    Some(&cache),
                )
            })
            .await;

            manager.finish_job(&req_clone, &done);
            drop(permit);

            match outcome {
                Ok(Ok(Some(_final_wf))) => {
                    // Terminal "complete" event was already emitted by analyze_file_progressive
                }
                Ok(Ok(None)) => {
                    emit(WaveformProgressEvent {
                        request_id: req_clone,
                        track_id: tid_clone,
                        path: path.to_string_lossy().to_string(),
                        status: "cancelled".to_string(),
                        progress_ratio: 0.0,
                        waveform: None,
                        error: None,
                    });
                }
                Ok(Err(err)) => {
                    if !cancel.load(Ordering::SeqCst) {
                        emit(WaveformProgressEvent {
                            request_id: req_clone,
                            track_id: tid_clone,
                            path: path.to_string_lossy().to_string(),
                            status: "failed".to_string(),
                            progress_ratio: 0.0,
                            waveform: None,
                            error: Some(err.to_string()),
                        });
                    }
                }
                Err(join_err) => {
                    if !cancel.load(Ordering::SeqCst) {
                        emit(WaveformProgressEvent {
                            request_id: req_clone,
                            track_id: tid_clone,
                            path: path.to_string_lossy().to_string(),
                            status: "failed".to_string(),
                            progress_ratio: 0.0,
                            waveform: None,
                            error: Some(join_err.to_string()),
                        });
                    }
                }
            }
        });

        WaveformStartResponse {
            request_id,
            track_id,
            cache_hit: false,
            waveform: None,
        }
    }

    fn finish_job(&self, request_id: &str, done: &Arc<(Mutex<bool>, Condvar)>) {
        self.active_jobs.lock().remove(request_id);
        let (lock, cvar) = &**done;
        let mut finished = lock.lock();
        *finished = true;
        cvar.notify_all();
    }
}

/// Synchronous full-track progressive analyzer.
/// Returns `Ok(Some(WaveformData))` on completion, `Ok(None)` if cancelled.
#[allow(clippy::too_many_arguments)]
pub fn analyze_file_progressive<F>(
    path: &Path,
    track_id: &str,
    duration_hint_ms: u64,
    target_bins: usize,
    cancel: &AtomicBool,
    on_snapshot: F,
    cache: Option<&WaveformCache>,
) -> AppResult<Option<WaveformData>>
where
    F: Fn(f32, WaveformData),
{
    if cancel.load(Ordering::SeqCst) {
        return Ok(None);
    }

    // Background content-hash cache lookup (hits after tag edits / renames without blocking UI)
    if let Some(c) = cache {
        if let Some((cached, _)) = c.get(path, track_id, target_bins) {
            on_snapshot(1.0, cached.clone());
            return Ok(Some(cached));
        }
    }

    let mut stream = OpenedAudioStream::open(path)?;
    // Decode the first packet before sizing filter banks so containers that refine
    // sample rate or channel mask on packet 1 (e.g. HE-AAC/ADTS) use the exact spec.
    let Some(first_chunk) = stream.decode_next_chunk()? else {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "Audio stream contained zero decodable PCM frames".to_string(),
        });
    };

    let sr = stream.info.sample_rate.max(1);
    let ch = stream.info.channels.max(1);

    let estimated_frames = stream.estimated_total_frames().unwrap_or_else(|| {
        if duration_hint_ms > 0 {
            ((duration_hint_ms as u128 * sr as u128) / 1000) as u64
        } else {
            0
        }
    });

    let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
        track_id: track_id.to_string(),
        sample_rate: sr,
        source_channels: ch,
        estimated_total_frames: estimated_frames,
        target_bins,
        samples_per_bin_override: None,
        mix_mode: ChannelMixMode::PhaseSafePerChannel,
        normalization_mode: NormalizationMode::SilenceGated,
        flush_partial_tail: true,
    });

    acc.feed_chunk_f32(&first_chunk.interleaved, first_chunk.channels);

    let mut last_emit = Instant::now();
    let mut chunks_seen = 1usize;

    loop {
        if chunks_seen.is_multiple_of(CANCEL_CHECK_INTERVAL_CHUNKS) && cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }

        let Some(chunk) = stream.decode_next_chunk()? else {
            break;
        };
        chunks_seen += 1;

        let added_bins = acc.feed_chunk_f32(&chunk.interleaved, chunk.channels);

        if added_bins > 0 && last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
            if cancel.load(Ordering::SeqCst) {
                return Ok(None);
            }
            let ratio = if estimated_frames > 0 {
                (acc.total_frames_decoded() as f32 / estimated_frames as f32).clamp(0.0, 0.99)
            } else {
                0.5
            };
            on_snapshot(ratio, acc.snapshot());
            last_emit = Instant::now();
        }
    }

    // Explicitly drop the stream (and its std::fs::File handle) before finalizing/caching
    drop(stream);

    if cancel.load(Ordering::SeqCst) {
        return Ok(None);
    }

    if acc.total_frames_decoded() == 0 {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "Audio stream contained zero decodable PCM frames".to_string(),
        });
    }

    let final_wf = acc.finish();
    if let Some(c) = cache {
        c.put(path, target_bins, None, &final_wf);
    }
    on_snapshot(1.0, final_wf.clone());
    Ok(Some(final_wf))
}

/// Convenience synchronous one-shot analyzer for tests and CLI benchmarks.
pub fn analyze_file_sync(
    path: &Path,
    track_id: &str,
    target_bins: usize,
    mix_mode: ChannelMixMode,
    normalization_mode: NormalizationMode,
    flush_partial_tail: bool,
) -> AppResult<WaveformData> {
    let mut stream = OpenedAudioStream::open(path)?;
    let Some(first_chunk) = stream.decode_next_chunk()? else {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "Audio stream contained zero decodable PCM frames".to_string(),
        });
    };
    let sr = stream.info.sample_rate.max(1);
    let ch = stream.info.channels.max(1);
    let estimated_frames = stream.estimated_total_frames().unwrap_or(0);

    let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
        track_id: track_id.to_string(),
        sample_rate: sr,
        source_channels: ch,
        estimated_total_frames: estimated_frames,
        target_bins,
        samples_per_bin_override: None,
        mix_mode,
        normalization_mode,
        flush_partial_tail,
    });

    acc.feed_chunk_f32(&first_chunk.interleaved, first_chunk.channels);

    while let Some(chunk) = stream.decode_next_chunk()? {
        acc.feed_chunk_f32(&chunk.interleaved, chunk.channels);
    }

    if acc.total_frames_decoded() == 0 {
        return Err(TagDeckError::CorruptedFile {
            path: path.display().to_string(),
            message: "Audio stream contained zero decodable PCM frames".to_string(),
        });
    }

    Ok(acc.finish())
}
