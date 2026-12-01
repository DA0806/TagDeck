use std::time::Duration;
use symphonia::core::units::{Time, TimeBase};

/// Converts a Symphonia `Time` into `std::time::Duration` without precision bugs.
#[inline]
pub fn time_to_duration(t: Time) -> Duration {
    let frac = if t.frac.is_finite() {
        t.frac.clamp(0.0, 0.999_999_999)
    } else {
        0.0
    };
    Duration::from_secs(t.seconds) + Duration::from_secs_f64(frac)
}

/// Converts a `std::time::Duration` into a Symphonia `Time`.
#[inline]
pub fn duration_to_time(d: Duration) -> Time {
    Time::new(d.as_secs(), d.subsec_nanos() as f64 / 1_000_000_000.0)
}

/// Converts a frame count at `sample_rate` Hz to rounded milliseconds.
#[inline]
pub fn frames_to_ms(frames: u64, sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    ((frames as u128 * 1000 + (sample_rate as u128 / 2)) / sample_rate as u128) as u64
}

/// Converts a frame count at `sample_rate` Hz to `Duration`.
#[inline]
pub fn frames_to_duration(frames: u64, sample_rate: u32) -> Duration {
    if sample_rate == 0 {
        return Duration::ZERO;
    }
    let secs = frames / sample_rate as u64;
    let rem_frames = frames % sample_rate as u64;
    let nanos = ((rem_frames as u128 * 1_000_000_000) / sample_rate as u128) as u32;
    Duration::new(secs, nanos)
}

/// Converts milliseconds at `sample_rate` Hz to frame count.
#[inline]
pub fn ms_to_frames(ms: u64, sample_rate: u32) -> u64 {
    ((ms as u128 * sample_rate as u128) / 1000) as u64
}

/// Converts `Duration` at `sample_rate` Hz to frame count.
#[inline]
pub fn duration_to_frames(d: Duration, sample_rate: u32) -> u64 {
    let whole = d.as_secs() as u128 * sample_rate as u128;
    let sub = (d.subsec_nanos() as u128 * sample_rate as u128) / 1_000_000_000;
    (whole + sub) as u64
}

/// Maps a Symphonia packet timestamp into an audio frame index at `sample_rate`.
#[inline]
pub fn packet_ts_to_frame(
    pkt_ts: u64,
    start_ts: u64,
    time_base: Option<TimeBase>,
    sample_rate: u32,
) -> u64 {
    let rel_ts = pkt_ts.saturating_sub(start_ts);
    let Some(tb) = time_base else {
        return rel_ts;
    };
    if sample_rate > 0 && tb.numer == 1 && tb.denom == sample_rate {
        return rel_ts;
    }
    let t = tb.calc_time(rel_ts);
    let whole = t.seconds as u128 * sample_rate as u128;
    let frac = if t.frac.is_finite() {
        (t.frac.clamp(0.0, 0.999_999_999) * sample_rate as f64).round() as u128
    } else {
        0
    };
    (whole + frac) as u64
}

/// Reconciles track duration across metadata, container/codec header, and exact decoded PCM length.
/// Exact decoded length always wins when > 0, followed by codec header duration, then metadata.
#[inline]
pub fn reconcile_duration_ms(
    metadata_ms: u64,
    codec_ms: Option<u64>,
    decoded_exact_ms: Option<u64>,
) -> u64 {
    if let Some(exact) = decoded_exact_ms {
        if exact > 0 {
            return exact;
        }
    }
    if let Some(codec) = codec_ms {
        if codec > 0 {
            return codec;
        }
    }
    metadata_ms
}
