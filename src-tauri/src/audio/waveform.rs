use std::fs::File;
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::errors::{AppResult, TagDeckError};

pub fn extract_waveform_peaks(path: &Path, bins: usize) -> AppResult<Vec<f32>> {
    let target_bins = bins.clamp(32, 512);
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "opus" {
        // WebView handles opus playback; return neutral flat envelope
        return Ok(vec![0.28; target_bins]);
    }

    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if !ext.is_empty() {
        hint.with_extension(&ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| TagDeckError::PlaybackError("No default audio track".to_string()))?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;

    let mut raw_peaks: Vec<f32> = Vec::with_capacity(2048);
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    // Sample packets evenly so even 60-minute DJ mixes decode in milliseconds
    let total_frames = codec_params.n_frames.unwrap_or(0);
    let max_packets_to_decode = if total_frames > 0 { 1500 } else { 1200 };
    let mut decoded_packets = 0usize;

    loop {
        if decoded_packets >= max_packets_to_decode {
            break;
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => continue,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        if let Ok(decoded) = decoder.decode(&packet) {
            decoded_packets += 1;
            let spec = *decoded.spec();
            let buf = sample_buf.get_or_insert_with(|| {
                SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
            });
            buf.copy_interleaved_ref(decoded);
            let mut max_amp = 0.0f32;
            for &s in buf.samples().iter().step_by(4) {
                let a = s.abs();
                if a > max_amp {
                    max_amp = a;
                }
            }
            raw_peaks.push(max_amp.min(1.0));
        }
    }

    if raw_peaks.is_empty() {
        return Ok(vec![0.15; target_bins]);
    }

    let mut out = Vec::with_capacity(target_bins);
    for i in 0..target_bins {
        let start = i * raw_peaks.len() / target_bins;
        let end = ((i + 1) * raw_peaks.len() / target_bins).max(start + 1).min(raw_peaks.len());
        let peak = raw_peaks[start..end]
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        out.push((peak * 0.92 + 0.08).min(1.0));
    }

    Ok(out)
}
