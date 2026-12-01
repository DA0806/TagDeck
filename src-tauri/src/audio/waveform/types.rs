use serde::{Deserialize, Serialize};

pub const ALGORITHM_VERSION: &str = "td-club-sos-v1";
pub const DEFAULT_WAVEFORM_BINS: usize = 3072;
pub const LONG_TRACK_WAVEFORM_BINS: usize = 4096;
pub const LONG_TRACK_THRESHOLD_MS: u64 = 10 * 60 * 1000; // 10 minutes
pub const MAX_ACCUMULATOR_BINS: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChannelMixMode {
    /// Averages all channels to mono before filtering (exact Tidal-Extractor parity mode).
    MonoDownmixReference,
    /// Filters each channel independently with its own stateful SOS bank, then aggregates
    /// via constant-power RMS across channels so 180-degree out-of-phase stereo never cancels.
    PhaseSafePerChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NormalizationMode {
    /// Strict per-band max division (exact Tidal-Extractor parity mode).
    StrictReference,
    /// Silence-gated per-band normalization preventing noise-floor amplification in silent bands.
    SilenceGated,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BandScalars {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WaveformBands {
    pub low: Vec<f32>,
    pub mid: Vec<f32>,
    pub high: Vec<f32>,
}

/// Objective per-bin amplitude statistics across the mixed audio stream.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BinMetrics {
    pub min_amplitude: Vec<f32>,
    pub max_amplitude: Vec<f32>,
    pub abs_peak: Vec<f32>,
    pub true_rms: Vec<f32>,
    pub sample_count: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformData {
    pub track_id: String,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: usize,
    pub samples_per_bin: usize,
    pub total_bins: usize,
    pub analyzed_bins: usize,
    pub total_frames_decoded: u64,
    pub complete: bool,
    pub algorithm_version: String,
    /// Normalized `[0, 1]` bands used for rendering (raw during provisional streaming snapshots).
    pub bands: WaveformBands,
    /// Unnormalized peak-to-peak `[0, 1]` bands on the 16-bit reference scale (`abs(max-min)/65536`).
    pub raw_bands: WaveformBands,
    pub normalization_factors: BandScalars,
    pub band_peaks: BandScalars,
    pub band_rms_summary: BandScalars,
    pub bin_metrics: BinMetrics,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformProgressEvent {
    pub request_id: String,
    pub track_id: String,
    pub path: String,
    pub status: String, // "queued" | "processing" | "complete" | "failed" | "cancelled"
    pub progress_ratio: f32,
    pub waveform: Option<WaveformData>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformStartResponse {
    pub request_id: String,
    pub track_id: String,
    pub cache_hit: bool,
    pub waveform: Option<WaveformData>,
}
