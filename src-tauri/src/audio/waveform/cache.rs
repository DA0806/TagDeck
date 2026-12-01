use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::audio::integrity::compute_audio_stream_sha256;
use crate::audio::waveform::types::{WaveformData, ALGORITHM_VERSION};
use crate::filesystem::scope::normalize_key;
use crate::metadata::validation::modified_ms;

const MEMORY_LRU_CAPACITY: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatAliasEntry {
    file_size_bytes: u64,
    modified_ms: i64,
    target_bins: usize,
    algorithm_version: String,
    audio_sha256: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StatIndex {
    aliases: HashMap<String, StatAliasEntry>,
}

struct MemoryLru {
    map: HashMap<String, WaveformData>,
    order: VecDeque<String>,
}

impl MemoryLru {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&mut self, key: &str) -> Option<WaveformData> {
        let val = self.map.get(key)?.clone();
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_string());
        Some(val)
    }

    fn insert(&mut self, key: String, val: WaveformData) {
        if self.map.contains_key(&key) {
            self.order.retain(|k| k != &key);
        } else if self.map.len() >= MEMORY_LRU_CAPACITY {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, val);
    }
}

/// Content-addressed persistent waveform cache stored in `<appDataDir>/waveform_cache/`.
/// Fast stat lookup avoids touching disk audio files on unchanged tracks, while
/// audio-stream SHA-256 identity survives tag edits (title, artist, artwork) and file renames!
pub struct WaveformCache {
    dir: PathBuf,
    memory: Mutex<MemoryLru>,
    stat_index: Mutex<StatIndex>,
}

impl WaveformCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        let index_path = cache_dir.join("stat_index.json");
        let stat_index = std::fs::read_to_string(&index_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<StatIndex>(&raw).ok())
            .unwrap_or_default();

        Self {
            dir: cache_dir,
            memory: Mutex::new(MemoryLru::new()),
            stat_index: Mutex::new(stat_index),
        }
    }

    fn stat_key(path: &Path, target_bins: usize) -> String {
        format!("{}::{}::{}", normalize_key(path), target_bins, ALGORITHM_VERSION)
    }

    fn content_key(audio_sha256: &str, target_bins: usize) -> String {
        let mut h = Sha256::new();
        h.update(audio_sha256.as_bytes());
        h.update(b"::");
        h.update(target_bins.to_string().as_bytes());
        h.update(b"::");
        h.update(ALGORITHM_VERSION.as_bytes());
        hex::encode(h.finalize())
    }

    fn entry_path(&self, content_key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", content_key))
    }

    fn read_disk_entry(&self, content_key: &str) -> Option<WaveformData> {
        let path = self.entry_path(content_key);
        let raw = std::fs::read_to_string(path).ok()?;
        let wf: WaveformData = serde_json::from_str(&raw).ok()?;
        if wf.algorithm_version != ALGORITHM_VERSION || !wf.complete {
            return None;
        }
        Some(wf)
    }

    fn save_stat_index_locked(&self, index: &StatIndex) {
        let _ = std::fs::create_dir_all(&self.dir);
        let index_path = self.dir.join("stat_index.json");
        if let Ok(json) = serde_json::to_string(index) {
            let _ = std::fs::write(index_path, json);
        }
    }

    /// Fast in-memory LRU + `(path, size, mtime)` stat-index lookup without hashing the file on disk.
    /// Suitable for synchronous UI-thread checks (< 0.1 ms).
    pub fn get_fast_stat(
        &self,
        path: &Path,
        track_id: &str,
        target_bins: usize,
    ) -> Option<(WaveformData, Option<String>)> {
        let meta = std::fs::metadata(path).ok()?;
        let file_size = meta.len();
        let mod_ms = modified_ms(path).unwrap_or(0);
        let sk = Self::stat_key(path, target_bins);

        let stat_sha = {
            let idx = self.stat_index.lock();
            idx.aliases.get(&sk).and_then(|e| {
                if e.file_size_bytes == file_size
                    && e.modified_ms == mod_ms
                    && e.target_bins == target_bins
                    && e.algorithm_version == ALGORITHM_VERSION
                {
                    Some(e.audio_sha256.clone())
                } else {
                    None
                }
            })
        };

        if let Some(sha) = stat_sha {
            let ck = Self::content_key(&sha, target_bins);
            if let Some(mut wf) = self.memory.lock().get(&ck) {
                wf.track_id = track_id.to_string();
                return Some((wf, Some(sha)));
            }
            if let Some(mut wf) = self.read_disk_entry(&ck) {
                self.memory.lock().insert(ck, wf.clone());
                wf.track_id = track_id.to_string();
                return Some((wf, Some(sha)));
            }
        }

        None
    }

    /// Attempts fast lookup via `(path, size, mtime)` first, then falls back to
    /// `compute_audio_stream_sha256` so pure tag edits still hit the cached waveform.
    pub fn get(&self, path: &Path, track_id: &str, target_bins: usize) -> Option<(WaveformData, Option<String>)> {
        if let Some(hit) = self.get_fast_stat(path, track_id, target_bins) {
            return Some(hit);
        }

        let meta = std::fs::metadata(path).ok()?;
        let file_size = meta.len();
        let mod_ms = modified_ms(path).unwrap_or(0);
        let sk = Self::stat_key(path, target_bins);

        // 2. Stat missed (e.g. tags edited or file renamed): check audio stream SHA-256
        let sha = compute_audio_stream_sha256(path).ok()?;
        let ck = Self::content_key(&sha, target_bins);

        let hit = self
            .memory
            .lock()
            .get(&ck)
            .or_else(|| {
                let wf = self.read_disk_entry(&ck)?;
                self.memory.lock().insert(ck.clone(), wf.clone());
                Some(wf)
            });

        if let Some(mut wf) = hit {
            // Refresh stat alias so subsequent lookups are instant
            {
                let mut idx = self.stat_index.lock();
                idx.aliases.insert(
                    sk,
                    StatAliasEntry {
                        file_size_bytes: file_size,
                        modified_ms: mod_ms,
                        target_bins,
                        algorithm_version: ALGORITHM_VERSION.to_string(),
                        audio_sha256: sha.clone(),
                    },
                );
                self.save_stat_index_locked(&idx);
            }
            wf.track_id = track_id.to_string();
            return Some((wf, Some(sha)));
        }

        None
    }

    pub fn put(
        &self,
        path: &Path,
        target_bins: usize,
        known_audio_sha256: Option<String>,
        waveform: &WaveformData,
    ) {
        if !waveform.complete {
            return;
        }
        let Some(sha) = known_audio_sha256.or_else(|| compute_audio_stream_sha256(path).ok()) else {
            return;
        };
        let ck = Self::content_key(&sha, target_bins);
        self.memory.lock().insert(ck.clone(), waveform.clone());

        let _ = std::fs::create_dir_all(&self.dir);
        let entry_path = self.entry_path(&ck);
        if let Ok(json) = serde_json::to_string(waveform) {
            let _ = std::fs::write(entry_path, json);
        }

        if let Ok(meta) = std::fs::metadata(path) {
            let file_size = meta.len();
            let mod_ms = modified_ms(path).unwrap_or(0);
            let sk = Self::stat_key(path, target_bins);
            let mut idx = self.stat_index.lock();
            idx.aliases.insert(
                sk,
                StatAliasEntry {
                    file_size_bytes: file_size,
                    modified_ms: mod_ms,
                    target_bins,
                    algorithm_version: ALGORITHM_VERSION.to_string(),
                    audio_sha256: sha,
                },
            );
            self.save_stat_index_locked(&idx);
        }
    }
}
