use crate::audio::waveform::types::{BandScalars, NormalizationMode, WaveformBands};

/// Any band whose maximum raw peak-to-peak amplitude is below `4 / 65536` (~ -84 dBFS)
/// is treated as true digital silence so quantization/stopband leakage is never amplified.
pub const ABSOLUTE_SILENCE_GATE: f32 = 4.0 / 65536.0;

/// Minimum normalization denominator so quiet signals or residual filter leakage
/// in an otherwise unused band cannot be blown up to 1.0.
pub const MIN_NORMALIZATION_CEILING: f32 = 0.015;

/// Minimum fraction of the track's loudest band peak used as floor for quiet bands.
pub const CROSS_BAND_RELATIVE_FLOOR: f32 = 0.04;

pub struct NormalizationResult {
    pub normalized: WaveformBands,
    pub factors: BandScalars,
    pub peaks: BandScalars,
}

fn max_slice(vals: &[f32]) -> f32 {
    vals.iter().copied().fold(0.0_f32, f32::max)
}

fn gate_silence(vals: &[f32]) -> Vec<f32> {
    vals.iter()
        .map(|&v| if v < ABSOLUTE_SILENCE_GATE { 0.0 } else { v })
        .collect()
}

/// Applies final per-band normalization without mutating the underlying raw band values.
/// Call only upon completion (provisional snapshots keep raw metrics for visual stability).
pub fn normalize_bands(raw: &WaveformBands, mode: NormalizationMode) -> NormalizationResult {
    match mode {
        NormalizationMode::StrictReference => {
            let p_low = max_slice(&raw.low);
            let p_mid = max_slice(&raw.mid);
            let p_high = max_slice(&raw.high);

            let f_low = if p_low > 0.0 { 1.0 / p_low } else { 0.0 };
            let f_mid = if p_mid > 0.0 { 1.0 / p_mid } else { 0.0 };
            let f_high = if p_high > 0.0 { 1.0 / p_high } else { 0.0 };

            let scale = |vals: &[f32], factor: f32| -> Vec<f32> {
                if factor <= 0.0 {
                    vec![0.0; vals.len()]
                } else {
                    vals.iter().map(|&v| (v * factor).min(1.0)).collect()
                }
            };

            NormalizationResult {
                normalized: WaveformBands {
                    low: scale(&raw.low, f_low),
                    mid: scale(&raw.mid, f_mid),
                    high: scale(&raw.high, f_high),
                },
                factors: BandScalars {
                    low: f_low,
                    mid: f_mid,
                    high: f_high,
                },
                peaks: BandScalars {
                    low: p_low,
                    mid: p_mid,
                    high: p_high,
                },
            }
        }
        NormalizationMode::SilenceGated => {
            let gated_low = gate_silence(&raw.low);
            let gated_mid = gate_silence(&raw.mid);
            let gated_high = gate_silence(&raw.high);

            let p_low = max_slice(&gated_low);
            let p_mid = max_slice(&gated_mid);
            let p_high = max_slice(&gated_high);

            let global_max = p_low.max(p_mid).max(p_high);
            let rel_floor = global_max * CROSS_BAND_RELATIVE_FLOOR;

            let calc_factor = |peak: f32| -> f32 {
                if peak < ABSOLUTE_SILENCE_GATE {
                    0.0
                } else {
                    let denom = peak.max(MIN_NORMALIZATION_CEILING).max(rel_floor);
                    1.0 / denom
                }
            };

            let f_low = calc_factor(p_low);
            let f_mid = calc_factor(p_mid);
            let f_high = calc_factor(p_high);

            let scale = |vals: &[f32], factor: f32| -> Vec<f32> {
                if factor <= 0.0 {
                    vec![0.0; vals.len()]
                } else {
                    vals.iter().map(|&v| (v * factor).min(1.0)).collect()
                }
            };

            NormalizationResult {
                normalized: WaveformBands {
                    low: scale(&gated_low, f_low),
                    mid: scale(&gated_mid, f_mid),
                    high: scale(&gated_high, f_high),
                },
                factors: BandScalars {
                    low: f_low,
                    mid: f_mid,
                    high: f_high,
                },
                peaks: BandScalars {
                    low: p_low,
                    mid: p_mid,
                    high: p_high,
                },
            }
        }
    }
}
