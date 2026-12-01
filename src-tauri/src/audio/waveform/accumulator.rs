use crate::audio::decoder::f32_to_s16_scale;
use crate::audio::timeline::frames_to_ms;
use crate::audio::waveform::bands::ClubBandFilterBank;
use crate::audio::waveform::normalization::normalize_bands;
use crate::audio::waveform::types::{
    ALGORITHM_VERSION, BandScalars, BinMetrics, ChannelMixMode, MAX_ACCUMULATOR_BINS,
    NormalizationMode, WaveformBands, WaveformData,
};

#[derive(Debug, Clone)]
struct ChannelBandWindow {
    low_min: i32,
    low_max: i32,
    mid_min: i32,
    mid_max: i32,
    high_min: i32,
    high_max: i32,
}

impl Default for ChannelBandWindow {
    fn default() -> Self {
        Self {
            low_min: i32::MAX,
            low_max: i32::MIN,
            mid_min: i32::MAX,
            mid_max: i32::MIN,
            high_min: i32::MAX,
            high_max: i32::MIN,
        }
    }
}

impl ChannelBandWindow {
    #[inline]
    fn push(&mut self, low: f64, mid: f64, high: f64) {
        let l = (low as i32).clamp(-32768, 32767);
        let m = (mid as i32).clamp(-32768, 32767);
        let h = (high as i32).clamp(-32768, 32767);

        if l < self.low_min {
            self.low_min = l;
        }
        if l > self.low_max {
            self.low_max = l;
        }
        if m < self.mid_min {
            self.mid_min = m;
        }
        if m > self.mid_max {
            self.mid_max = m;
        }
        if h < self.high_min {
            self.high_min = h;
        }
        if h > self.high_max {
            self.high_max = h;
        }
    }

    #[inline]
    fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn metrics(&self) -> (f64, f64, f64) {
        if self.low_min > self.low_max {
            return (0.0, 0.0, 0.0);
        }
        let l = (self.low_max - self.low_min).abs() as f64 / 65536.0;
        let m = (self.mid_max - self.mid_min).abs() as f64 / 65536.0;
        let h = (self.high_max - self.high_min).abs() as f64 / 65536.0;
        (l, m, h)
    }
}

#[derive(Debug, Clone)]
struct ObjectiveWindow {
    min_s: f32,
    max_s: f32,
    abs_peak: f32,
    sum_sq: f64,
    count: u32,
}

impl Default for ObjectiveWindow {
    fn default() -> Self {
        Self {
            min_s: f32::INFINITY,
            max_s: f32::NEG_INFINITY,
            abs_peak: 0.0,
            sum_sq: 0.0,
            count: 0,
        }
    }
}

impl ObjectiveWindow {
    #[inline]
    fn push(&mut self, sample: f32) {
        if sample < self.min_s {
            self.min_s = sample;
        }
        if sample > self.max_s {
            self.max_s = sample;
        }
        let a = sample.abs();
        if a > self.abs_peak {
            self.abs_peak = a;
        }
        self.sum_sq += f64::from(sample) * f64::from(sample);
        self.count += 1;
    }

    #[inline]
    fn finish(&mut self) -> (f32, f32, f32, f32, u32) {
        if self.count == 0 {
            return (0.0, 0.0, 0.0, 0.0, 0);
        }
        let rms = (self.sum_sq / f64::from(self.count)).sqrt() as f32;
        let out = (self.min_s, self.max_s, self.abs_peak, rms, self.count);
        *self = Self::default();
        out
    }
}

pub struct AccumulatorConfig {
    pub track_id: String,
    pub sample_rate: u32,
    pub source_channels: usize,
    pub estimated_total_frames: u64,
    pub target_bins: usize,
    pub samples_per_bin_override: Option<usize>,
    pub mix_mode: ChannelMixMode,
    pub normalization_mode: NormalizationMode,
    pub flush_partial_tail: bool,
}

/// Stateful incremental multiband waveform accumulator.
/// Processes arbitrary PCM frame blocks with zero filter-state resets across boundaries
/// and bounded O(1) memory even for long DJ mixes or unknown/underestimated durations.
pub struct StreamingWaveformAccumulator {
    track_id: String,
    sample_rate: u32,
    source_channels: usize,
    filter_channels: usize,
    target_bins: usize,
    samples_per_bin: usize,
    estimated_total_frames: u64,
    mix_mode: ChannelMixMode,
    normalization_mode: NormalizationMode,
    flush_partial_tail: bool,

    filters: ClubBandFilterBank,
    ch_windows: Vec<ChannelBandWindow>,
    obj_window: ObjectiveWindow,
    frames_in_window: usize,
    total_frames_decoded: u64,

    raw_low: Vec<f32>,
    raw_mid: Vec<f32>,
    raw_high: Vec<f32>,

    sum_sq_low: f64,
    sum_sq_mid: f64,
    sum_sq_high: f64,

    bin_metrics: BinMetrics,
    complete: bool,
}

impl StreamingWaveformAccumulator {
    pub fn new(cfg: AccumulatorConfig) -> Self {
        let source_channels = cfg.source_channels.max(1);
        let target_bins = cfg.target_bins.max(32);
        let filter_channels = match cfg.mix_mode {
            ChannelMixMode::MonoDownmixReference => 1,
            ChannelMixMode::PhaseSafePerChannel => source_channels,
        };
        let samples_per_bin = if let Some(over) = cfg.samples_per_bin_override {
            over.max(2)
        } else if cfg.estimated_total_frames > 0 {
            ((cfg.estimated_total_frames as usize).div_ceil(target_bins)).max(2)
        } else {
            // Default fallback for streams without frame count: ~20ms/bin @ 44.1kHz, folds dynamically if needed
            ((cfg.sample_rate as usize) / 50).max(2)
        };

        Self {
            track_id: cfg.track_id,
            sample_rate: cfg.sample_rate,
            source_channels,
            filter_channels,
            target_bins,
            samples_per_bin,
            estimated_total_frames: cfg.estimated_total_frames,
            mix_mode: cfg.mix_mode,
            normalization_mode: cfg.normalization_mode,
            flush_partial_tail: cfg.flush_partial_tail,
            filters: ClubBandFilterBank::new(f64::from(cfg.sample_rate), filter_channels),
            ch_windows: vec![ChannelBandWindow::default(); filter_channels],
            obj_window: ObjectiveWindow::default(),
            frames_in_window: 0,
            total_frames_decoded: 0,
            raw_low: Vec::with_capacity(target_bins),
            raw_mid: Vec::with_capacity(target_bins),
            raw_high: Vec::with_capacity(target_bins),
            sum_sq_low: 0.0,
            sum_sq_mid: 0.0,
            sum_sq_high: 0.0,
            bin_metrics: BinMetrics {
                min_amplitude: Vec::with_capacity(target_bins),
                max_amplitude: Vec::with_capacity(target_bins),
                abs_peak: Vec::with_capacity(target_bins),
                true_rms: Vec::with_capacity(target_bins),
                sample_count: Vec::with_capacity(target_bins),
            },
            complete: false,
        }
    }

    pub fn samples_per_bin(&self) -> usize {
        self.samples_per_bin
    }

    pub fn analyzed_bins(&self) -> usize {
        self.raw_low.len()
    }

    pub fn total_frames_decoded(&self) -> u64 {
        self.total_frames_decoded
    }

    /// Feeds interleaved normalized `f32` PCM (`[-1.0, 1.0]`) frames assuming `self.source_channels`.
    /// Returns the number of newly completed bins.
    pub fn feed_interleaved_f32(&mut self, interleaved: &[f32]) -> usize {
        self.feed_chunk_f32(interleaved, self.source_channels)
    }

    /// Feeds interleaved normalized `f32` PCM frames with an explicit chunk channel count,
    /// safely adapting mid-stream channel count transitions without out-of-bounds panics.
    pub fn feed_chunk_f32(&mut self, interleaved: &[f32], chunk_channels: usize) -> usize {
        let ch_count = chunk_channels.max(1);
        if self.complete || interleaved.len() < ch_count {
            return 0;
        }
        let frames = interleaved.len() / ch_count;
        let mut newly_completed = 0usize;

        for f in 0..frames {
            let base = f * ch_count;
            let frame_slice = &interleaved[base..base + ch_count];

            match self.mix_mode {
                ChannelMixMode::MonoDownmixReference => {
                    let mut sum_s16 = 0.0_f64;
                    let mut sum_f32 = 0.0_f32;
                    for &s in frame_slice {
                        sum_s16 += f32_to_s16_scale(s);
                        sum_f32 += s;
                    }
                    let inv = 1.0 / ch_count as f64;
                    let mono_s16 = sum_s16 * inv;
                    let mono_f32 = sum_f32 / ch_count as f32;
                    let (l, m, h) = self.filters.process_channel_sample(0, mono_s16);
                    self.ch_windows[0].push(l, m, h);
                    self.obj_window.push(mono_f32);
                }
                ChannelMixMode::PhaseSafePerChannel => {
                    // Objective envelope uses peak-preserving signed dominant sample so out-of-phase
                    // stereo components don't vanish, while each channel filters independently.
                    let mut max_abs_s = 0.0_f32;
                    let mut dominant_s = 0.0_f32;
                    if ch_count == self.filter_channels {
                        for (ch, &s) in frame_slice.iter().enumerate() {
                            let s16 = f32_to_s16_scale(s);
                            let (l, m, h) = self.filters.process_channel_sample(ch, s16);
                            self.ch_windows[ch].push(l, m, h);
                            let a = s.abs();
                            if a >= max_abs_s {
                                max_abs_s = a;
                                dominant_s = s;
                            }
                        }
                    } else {
                        // Mid-stream channel count changed (e.g. mono intro -> stereo drop):
                        // map safely onto configured filter channels without resizing filters.
                        for ch in 0..self.filter_channels {
                            let s = frame_slice[ch.min(ch_count - 1)];
                            let s16 = f32_to_s16_scale(s);
                            let (l, m, h) = self.filters.process_channel_sample(ch, s16);
                            self.ch_windows[ch].push(l, m, h);
                            let a = s.abs();
                            if a >= max_abs_s {
                                max_abs_s = a;
                                dominant_s = s;
                            }
                        }
                        for &s in frame_slice.iter().skip(self.filter_channels) {
                            let a = s.abs();
                            if a >= max_abs_s {
                                max_abs_s = a;
                                dominant_s = s;
                            }
                        }
                    }
                    self.obj_window.push(dominant_s);
                }
            }

            self.frames_in_window += 1;
            self.total_frames_decoded += 1;

            if self.frames_in_window >= self.samples_per_bin {
                self.flush_current_window();
                newly_completed += 1;
            }
        }

        newly_completed
    }

    /// Feeds mono signed-16-bit samples directly on the `[-32768.0, 32767.0]` float scale.
    /// Used by reference equivalence tests comparing bit-for-bit against `StreamingWaveformGenerator`.
    pub fn feed_mono_s16_f64(&mut self, samples: &[f64]) -> usize {
        if self.complete || samples.is_empty() {
            return 0;
        }
        let mut newly_completed = 0usize;
        for &s16 in samples {
            let (l, m, h) = self.filters.process_channel_sample(0, s16);
            self.ch_windows[0].push(l, m, h);
            self.obj_window.push((s16 / 32768.0) as f32);
            self.frames_in_window += 1;
            self.total_frames_decoded += 1;
            if self.frames_in_window >= self.samples_per_bin {
                self.flush_current_window();
                newly_completed += 1;
            }
        }
        newly_completed
    }

    fn flush_current_window(&mut self) {
        if self.frames_in_window == 0 {
            return;
        }

        let (low_val, mid_val, high_val) = if self.filter_channels == 1 {
            let (l, m, h) = self.ch_windows[0].metrics();
            self.ch_windows[0].reset();
            (l as f32, m as f32, h as f32)
        } else {
            // Constant-power RMS aggregation across channels prevents 180-deg phase cancellation
            // while remaining numerically identical on identical L/R mono signals.
            let mut sum_l2 = 0.0_f64;
            let mut sum_m2 = 0.0_f64;
            let mut sum_h2 = 0.0_f64;
            for w in &mut self.ch_windows {
                let (l, m, h) = w.metrics();
                w.reset();
                sum_l2 += l * l;
                sum_m2 += m * m;
                sum_h2 += h * h;
            }
            let inv = 1.0 / self.filter_channels as f64;
            (
                (sum_l2 * inv).sqrt() as f32,
                (sum_m2 * inv).sqrt() as f32,
                (sum_h2 * inv).sqrt() as f32,
            )
        };

        self.raw_low.push(low_val);
        self.raw_mid.push(mid_val);
        self.raw_high.push(high_val);

        self.sum_sq_low += f64::from(low_val) * f64::from(low_val);
        self.sum_sq_mid += f64::from(mid_val) * f64::from(mid_val);
        self.sum_sq_high += f64::from(high_val) * f64::from(high_val);

        let (min_s, max_s, abs_peak, rms, count) = self.obj_window.finish();
        self.bin_metrics.min_amplitude.push(min_s);
        self.bin_metrics.max_amplitude.push(max_s);
        self.bin_metrics.abs_peak.push(abs_peak);
        self.bin_metrics.true_rms.push(rms);
        self.bin_metrics.sample_count.push(count);

        self.frames_in_window = 0;

        // Keep memory strictly bounded if track turns out much longer than initial estimate
        if self.raw_low.len() >= MAX_ACCUMULATOR_BINS {
            self.fold_bins_half();
        }
    }

    fn fold_bins_half(&mut self) {
        let pairs = self.raw_low.len() / 2;
        if pairs == 0 {
            return;
        }
        let fold_max = |v: &mut Vec<f32>| {
            let mut next = Vec::with_capacity(pairs + (v.len() % 2));
            for i in 0..pairs {
                next.push(v[i * 2].max(v[i * 2 + 1]));
            }
            if v.len() % 2 == 1 {
                next.push(*v.last().unwrap());
            }
            *v = next;
        };

        fold_max(&mut self.raw_low);
        fold_max(&mut self.raw_mid);
        fold_max(&mut self.raw_high);

        let mut next_min = Vec::with_capacity(pairs + 1);
        let mut next_max = Vec::with_capacity(pairs + 1);
        let mut next_peak = Vec::with_capacity(pairs + 1);
        let mut next_rms = Vec::with_capacity(pairs + 1);
        let mut next_cnt = Vec::with_capacity(pairs + 1);

        let len = self.bin_metrics.min_amplitude.len();
        for i in 0..pairs {
            let a = i * 2;
            let b = a + 1;
            next_min.push(
                self.bin_metrics.min_amplitude[a].min(self.bin_metrics.min_amplitude[b]),
            );
            next_max.push(
                self.bin_metrics.max_amplitude[a].max(self.bin_metrics.max_amplitude[b]),
            );
            next_peak.push(self.bin_metrics.abs_peak[a].max(self.bin_metrics.abs_peak[b]));
            let r1 = f64::from(self.bin_metrics.true_rms[a]);
            let r2 = f64::from(self.bin_metrics.true_rms[b]);
            next_rms.push(((r1 * r1 + r2 * r2) * 0.5).sqrt() as f32);
            next_cnt.push(self.bin_metrics.sample_count[a] + self.bin_metrics.sample_count[b]);
        }
        if len % 2 == 1 {
            let last = len - 1;
            next_min.push(self.bin_metrics.min_amplitude[last]);
            next_max.push(self.bin_metrics.max_amplitude[last]);
            next_peak.push(self.bin_metrics.abs_peak[last]);
            next_rms.push(self.bin_metrics.true_rms[last]);
            next_cnt.push(self.bin_metrics.sample_count[last]);
        }
        self.bin_metrics.min_amplitude = next_min;
        self.bin_metrics.max_amplitude = next_max;
        self.bin_metrics.abs_peak = next_peak;
        self.bin_metrics.true_rms = next_rms;
        self.bin_metrics.sample_count = next_cnt;

        self.samples_per_bin = self.samples_per_bin.saturating_mul(2);
    }

    /// Finalizes the accumulator, optionally flushing the trailing partial bin,
    /// and returns the finalized normalized `WaveformData`.
    pub fn finish(&mut self) -> WaveformData {
        if !self.complete {
            if self.flush_partial_tail && self.frames_in_window > 0 {
                self.flush_current_window();
            } else {
                self.frames_in_window = 0;
                for w in &mut self.ch_windows {
                    w.reset();
                }
                self.obj_window = ObjectiveWindow::default();
            }
            self.complete = true;
        }
        self.snapshot()
    }

    pub fn snapshot(&self) -> WaveformData {
        let raw_bands = WaveformBands {
            low: self.raw_low.clone(),
            mid: self.raw_mid.clone(),
            high: self.raw_high.clone(),
        };

        let analyzed_bins = raw_bands.low.len();
        let estimated_bins = if self.estimated_total_frames > 0 {
            ((self.estimated_total_frames as usize) / self.samples_per_bin).max(1)
        } else {
            self.target_bins.max(analyzed_bins)
        };
        let total_bins = if self.complete {
            analyzed_bins.max(1)
        } else {
            estimated_bins.max(analyzed_bins).max(1)
        };

        let duration_frames = if self.complete {
            if self.total_frames_decoded > 0 {
                self.total_frames_decoded
            } else {
                self.estimated_total_frames
            }
        } else {
            self.estimated_total_frames.max(self.total_frames_decoded)
        };

        let n = analyzed_bins.max(1) as f64;
        let band_rms_summary = BandScalars {
            low: (self.sum_sq_low / n).sqrt() as f32,
            mid: (self.sum_sq_mid / n).sqrt() as f32,
            high: (self.sum_sq_high / n).sqrt() as f32,
        };

        if self.complete {
            let norm = normalize_bands(&raw_bands, self.normalization_mode);
            WaveformData {
                track_id: self.track_id.clone(),
                duration_ms: frames_to_ms(duration_frames, self.sample_rate),
                sample_rate: self.sample_rate,
                channels: self.source_channels,
                samples_per_bin: self.samples_per_bin,
                total_bins,
                analyzed_bins,
                total_frames_decoded: self.total_frames_decoded,
                complete: true,
                algorithm_version: ALGORITHM_VERSION.to_string(),
                bands: norm.normalized,
                raw_bands,
                normalization_factors: norm.factors,
                band_peaks: norm.peaks,
                band_rms_summary,
                bin_metrics: self.bin_metrics.clone(),
            }
        } else {
            let p_low = raw_bands.low.iter().copied().fold(0.0_f32, f32::max);
            let p_mid = raw_bands.mid.iter().copied().fold(0.0_f32, f32::max);
            let p_high = raw_bands.high.iter().copied().fold(0.0_f32, f32::max);

            WaveformData {
                track_id: self.track_id.clone(),
                duration_ms: frames_to_ms(duration_frames, self.sample_rate),
                sample_rate: self.sample_rate,
                channels: self.source_channels,
                samples_per_bin: self.samples_per_bin,
                total_bins,
                analyzed_bins,
                total_frames_decoded: self.total_frames_decoded,
                complete: false,
                algorithm_version: ALGORITHM_VERSION.to_string(),
                bands: raw_bands,
                raw_bands: WaveformBands::default(),
                normalization_factors: BandScalars {
                    low: 1.0,
                    mid: 1.0,
                    high: 1.0,
                },
                band_peaks: BandScalars {
                    low: p_low,
                    mid: p_mid,
                    high: p_high,
                },
                band_rms_summary,
                bin_metrics: BinMetrics::default(),
            }
        }
    }
}
